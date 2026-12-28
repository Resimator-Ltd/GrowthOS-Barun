//! The run loop: an agent works on a task, one step at a time, and another agent checks it.
//!
//! Each step is saved before the next begins, so a worker that is gone is followed by another one at
//! the step it had reached. Whatever acts on the world is only proposed to the gate, and the task
//! waits for it. What the agent thinks comes from outside, through [`Thinks`], and is not trusted:
//! an answer that cannot be used ends the task.

use std::pin::Pin;
use std::sync::Arc;

use growthos_domain::{AgentId, Clock, TaskId, WorkspaceId};
use growthos_gate::{self as gate, End, Outcome, Proposer};
use growthos_store::jobs::{self, Job};
use growthos_store::{Store, Work};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::records;
use crate::tasks::{self, Change, NewTask, Proof, State, Step, StepState, Task};

/// The kind of job that works on a task. It is about the task. There is one for each task.
pub const TASK: &str = "task";

/// How long the message with "Undo" is on the page after the owner sent work back, and a little more
/// (F48).
const UNDO_SHOWN: Duration = Duration::seconds(15);
/// How long until a task that has to wait is looked at again.
const SOON: Duration = Duration::seconds(30);
/// The longest wait after an answer that keeps failing.
const LONGEST: Duration = Duration::minutes(10);
/// How often one step may ask the gate for something that is not done then, and the checker may send
/// work back, before the task fails and the owner sees it.
const TRIES: i32 = 3;

/// What the owner reads when the agent itself had no word for it.
const NO_PROOF: &str = "This try gave no proof that the work was done.";
const UNUSABLE: &str = "The agent gave an answer that cannot be used.";
const TOO_OFTEN: &str = "One step asked three times for something that was not done.";
const MORE: &str = "One step wanted to do more after something had already been done.";
const UNSURE: &str =
    "Nobody knows whether something was done, and the agent wanted to do it again.";

type Later<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

/// No answer came. It is asked again later.
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[error("the agent gave no answer")]
pub struct NoAnswer;

/// Why a turn did not get done. The job comes back.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Gate(#[from] gate::Error),
    #[error(transparent)]
    NoAnswer(#[from] NoAnswer),
}

impl From<growthos_store::Error> for Error {
    fn from(error: growthos_store::Error) -> Self {
        Self::Gate(error.into())
    }
}

/// Something that an agent wants to do in the world, with the question for the owner.
pub trait Wish: Send + Sync {
    /// Calls [`gate::propose`] with what it is given, and does nothing else.
    fn propose<'a>(
        &'a self,
        work: &'a mut Work,
        from: &'a Proposer,
        key: &'a str,
        now: OffsetDateTime,
    ) -> Later<'a, Outcome, gate::Error>;
}

/// What came of thinking about a step.
pub enum Stepped {
    Did {
        /// What it found or did, for the steps after it.
        found: String,
        /// Counts for this try only. A new try needs new proof, also when it keeps this step.
        proof: Vec<Proof>,
    },
    /// It has to act, so the gate decides. The step is thought about again when that is over.
    Wants(Box<dyn Wish>),
    /// It cannot be done. The words are for the owner.
    Cannot { why: String },
}

/// What the checker says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Good,
    NotGood { why: String },
}

/// Thinks for an agent. It changes nothing in the world, and a step may be thought about again when
/// the worker went away in the middle. It must answer or give up well within [`jobs::LEASE`].
pub trait Thinks: Send + Sync {
    /// What `task.agent` makes of one step. `ended` is what became of what the step asked for
    /// last, also in an earlier try. Before that comes the last thing that was done or may have been.
    fn step<'a>(
        &'a self,
        task: &'a Task,
        position: i32,
        ended: &'a [End],
    ) -> Later<'a, Stepped, NoAnswer>;

    /// From which step on `task.agent` does the work again, after it was sent back.
    fn again<'a>(&'a self, task: &'a Task) -> Later<'a, i32, NoAnswer>;

    /// What `task.checker` says about the work. `ended` is what became of what each step asked for, by
    /// the position of the step.
    fn check<'a>(&'a self, task: &'a Task, ended: &'a [(i32, End)])
    -> Later<'a, Verdict, NoAnswer>;
}

/// Starts a task, and asks for it to be worked on.
///
/// # Errors
///
/// As [`tasks::start`].
pub async fn start(
    work: &mut Work,
    new: NewTask<'_>,
    now: OffsetDateTime,
) -> Result<TaskId, growthos_store::Error> {
    let id = tasks::start(work, new, now).await?;
    wake(work, id, now).await?;
    Ok(id)
}

/// The owner sends finished work back. The agent starts again when the owner can no longer press
/// "Undo" (F48).
///
/// # Errors
///
/// As [`tasks::change`].
pub async fn send_back(
    work: &mut Work,
    id: TaskId,
    round: i32,
    text: &str,
    now: OffsetDateTime,
) -> Result<(), growthos_store::Error> {
    tasks::change(work, id, round, Change::SendBack { text }, now).await?;
    wake(work, id, now + UNDO_SHOWN).await
}

/// Until when the page offers "Undo" for work that the owner sent back. Nothing when there is nothing to
/// take back: the checker sent it back, or the agent is at it.
#[must_use]
pub fn undo_until(task: &Task) -> Option<OffsetDateTime> {
    let there = task.state == State::SentBack && task.sent_back_by.is_none();
    let at = task
        .sent_back_at
        .filter(|_| there && task.at_work.is_none())?;
    Some(at + UNDO_SHOWN)
}

/// The owner lets the agent try again after it failed. It goes on at the step that was not done. If
/// all were done, it starts over.
///
/// # Errors
///
/// `RowNotFound` if the task did not fail in this try.
pub async fn try_again(
    work: &mut Work,
    id: TaskId,
    round: i32,
    now: OffsetDateTime,
) -> Result<(), growthos_store::Error> {
    tasks::hold(work, id, round).await?;
    let failed = tasks::task(work, id)
        .await?
        .filter(|task| task.state == State::Failed)
        .ok_or(sqlx::Error::RowNotFound)?;
    tasks::change(work, id, round, Change::GoOn, now).await?;
    let from = open_step(&failed).map_or(1, |step| step.position);
    tasks::reopen(work, id, round + 1, from).await?;
    wake(work, id, now).await
}

async fn wake(
    work: &mut Work,
    id: TaskId,
    at: OffsetDateTime,
) -> Result<(), growthos_store::Error> {
    let id = Uuid::from(id);
    jobs::wake(work, TASK, &format!("task:{id}"), id, at).await
}

/// The first step that is not done.
fn open_step(task: &Task) -> Option<&Step> {
    task.steps.iter().find(|step| step.state != StepState::Done)
}

/// What became of what a step asked for, the last at the end. Nothing while that is not final.
async fn ends_of(
    work: &mut Work,
    step: &Step,
    now: OffsetDateTime,
) -> Result<Option<Vec<End>>, Error> {
    let mut ends = Vec::new();
    for action in step.earlier.into_iter().chain(step.action) {
        let Some(end) = gate::end_of(work, action, now).await? else {
            return Ok(None);
        };
        ends.push(end);
    }
    Ok(Some(ends))
}

/// What is to be thought about.
#[derive(Debug)]
enum Turn {
    Step { position: i32, ended: Vec<End> },
    Check { ended: Vec<(i32, End)> },
    Again,
}

impl Turn {
    const fn who(&self, task: &Task) -> AgentId {
        match self {
            Self::Check { .. } => task.checker,
            Self::Step { .. } | Self::Again => task.agent,
        }
    }
}

/// What came of it.
enum Thought {
    Stepped(Stepped),
    Checked(Verdict),
    From(i32),
}

/// Whether the task is to be looked at again, and when.
enum Next {
    At(OffsetDateTime),
    Never,
}

/// Works on the tasks of one workspace.
pub struct Runner {
    pub store: Store,
    pub workspace: WorkspaceId,
    pub clock: Arc<dyn Clock>,
    pub mind: Arc<dyn Thinks>,
}

impl Runner {
    /// Does one step of the task that a [`TASK`] job is about, and saves it. The same job may come
    /// twice.
    ///
    /// # Errors
    ///
    /// No answer came, or the database refuses or cannot be reached. The job is delivered again.
    pub async fn deliver(&self, job: &Job) -> Result<(), Error> {
        let done = self.turn(job).await;
        if done.is_err() {
            let doubled = Duration::seconds(1_i64 << job.attempts.clamp(0, 10));
            // If this fails too, the lease runs out and the job comes back.
            let _ = self.rest(job, doubled.min(LONGEST)).await;
        }
        done
    }

    async fn turn(&self, job: &Job) -> Result<(), Error> {
        let Some((task, turn)) = self.begin(job).await? else {
            return Ok(());
        };
        let thought = match &turn {
            Turn::Step { position, ended } => {
                Thought::Stepped(self.mind.step(&task, *position, ended).await?)
            }
            Turn::Check { ended } => Thought::Checked(self.mind.check(&task, ended).await?),
            Turn::Again => Thought::From(self.mind.again(&task).await?),
        };
        match self.save(job, &task, &turn, thought).await {
            Err(error) if is_unusable(&error) => self.give_up(job, &task).await,
            saved => saved,
        }
    }

    /// Finds what is to be done next, and says in the task that it is being done. Nothing when
    /// nothing may begin now.
    async fn begin(&self, job: &Job) -> Result<Option<(Task, Turn)>, Error> {
        let now = self.clock.now();
        let id = TaskId::from(job.subject);
        let mut work = self.store.begin(self.workspace).await?;
        let Some(task) = tasks::task(&mut work, id).await? else {
            jobs::finish(&mut work, job, now).await?;
            work.commit().await?;
            return Ok(None);
        };
        let agent_may = may_work(&mut work, &task, task.agent).await?;
        let checker_may = may_work(&mut work, &task, task.checker).await?;
        // Before it was held the task may have changed. Then the job comes again.
        tasks::hold(&mut work, id, task.round).await?;
        if !jobs::is_held(&mut work, job).await? {
            return Ok(None);
        }
        let task = tasks::task(&mut work, id).await?.unwrap_or(task);
        let round = task.round;
        let turn = match task.state {
            State::Done | State::Failed => {
                jobs::finish(&mut work, job, now).await?;
                work.commit().await?;
                return Ok(None);
            }
            State::SentBack => Some(Turn::Again),
            State::Waiting | State::Running => match open_step(&task) {
                Some(step) => ends_of(&mut work, step, now)
                    .await?
                    .map(|ended| Turn::Step {
                        position: step.position,
                        ended,
                    }),
                None if task.proof.is_empty() => {
                    let why = Change::Fail { why: NO_PROOF };
                    tasks::change(&mut work, id, round, why, now).await?;
                    jobs::finish(&mut work, job, now).await?;
                    work.commit().await?;
                    return Ok(None);
                }
                None => {
                    let mut ended = Vec::new();
                    for step in &task.steps {
                        let ends = ends_of(&mut work, step, now).await?.unwrap_or_default();
                        ended.extend(ends.into_iter().map(|end| (step.position, end)));
                    }
                    Some(Turn::Check { ended })
                }
            },
        };
        let turn = turn.filter(|turn| match turn {
            Turn::Check { .. } => agent_may && checker_may,
            Turn::Step { .. } | Turn::Again => agent_may,
        });
        let Some(turn) = turn else {
            // Whoever was at it is gone.
            if task.at_work.is_some() {
                tasks::at_work(&mut work, id, round, None).await?;
            }
            jobs::go_on(&mut work, job, now + SOON).await?;
            work.commit().await?;
            return Ok(None);
        };
        if task.state == State::Waiting {
            tasks::change(&mut work, id, round, Change::GoOn, now).await?;
        }
        if let Turn::Step { position, .. } = turn {
            tasks::mark_step(&mut work, id, round, position, StepState::Doing).await?;
        }
        tasks::at_work(&mut work, id, round, Some(turn.who(&task))).await?;
        let task = tasks::task(&mut work, id).await?.unwrap_or(task);
        work.commit().await?;
        Ok(Some((task, turn)))
    }

    async fn save(
        &self,
        job: &Job,
        task: &Task,
        turn: &Turn,
        thought: Thought,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        let may = may_work(&mut work, task, task.agent).await?;
        if !still_at(&mut work, job, task).await? {
            // It took too long, and somebody else went on. Or the owner took the sending back.
            return Ok(());
        }
        tasks::at_work(&mut work, task.id, task.round, None).await?;
        let next = match (turn, thought) {
            (Turn::Step { position, ended }, Thought::Stepped(stepped)) => {
                self.stepped(
                    &mut work,
                    task,
                    (*position, ended.last().copied()),
                    stepped,
                    may,
                    now,
                )
                .await?
            }
            (_, Thought::Checked(verdict)) => checked(&mut work, task, &verdict, now).await?,
            (_, Thought::From(from)) => {
                tasks::change(&mut work, task.id, task.round, Change::GoOn, now).await?;
                // A step that does not exist is no answer, so everything is done again.
                let known = task.steps.iter().any(|step| step.position == from);
                let from = if known { from } else { 1 };
                tasks::reopen(&mut work, task.id, task.round + 1, from).await?;
                Next::At(now)
            }
            (Turn::Check { .. } | Turn::Again, Thought::Stepped(_)) => Next::At(now),
        };
        match next {
            Next::At(at) => jobs::go_on(&mut work, job, at).await?,
            Next::Never => jobs::finish(&mut work, job, now).await?,
        }
        Ok(work.commit().await?)
    }

    async fn stepped(
        &self,
        work: &mut Work,
        task: &Task,
        (position, ended): (i32, Option<End>),
        stepped: Stepped,
        may: bool,
        now: OffsetDateTime,
    ) -> Result<Next, Error> {
        let (id, round) = (task.id, task.round);
        match stepped {
            Stepped::Did { found, proof } => {
                tasks::finish_step(work, id, round, position, &found).await?;
                for proof in &proof {
                    tasks::prove(work, id, round, proof).await?;
                }
                Ok(Next::At(now))
            }
            Stepped::Cannot { why } => {
                tasks::change(work, id, round, Change::Fail { why: &why }, now).await?;
                Ok(Next::Never)
            }
            // Nothing is proposed after a stop. The step is thought about again when it is over.
            Stepped::Wants(_) if !may => Ok(Next::At(now + SOON)),
            Stepped::Wants(wish) => {
                let step = task.steps.iter().find(|step| step.position == position);
                let proposals = step.map_or(0, |step| step.proposals);
                // A step acts once, until the owner wants a new try. The checker is only another agent,
                // so a try that it started does not count as one.
                let acted = ended.filter(|end| *end != End::NotDone);
                let by_owner = proposals == 0 && task.sent_back_by.is_none();
                let why = match acted.filter(|_| !by_owner) {
                    Some(End::Unsure) => Some(UNSURE),
                    Some(_) => Some(MORE),
                    None => (proposals >= TRIES).then_some(TOO_OFTEN),
                };
                if let Some(why) = why {
                    tasks::change(work, id, round, Change::Fail { why }, now).await?;
                    return Ok(Next::Never);
                }
                let agent = records::agent(work, task.agent)
                    .await?
                    .ok_or(gate::Error::Unknown)?;
                let from = Proposer {
                    agent: agent.id,
                    team: agent.team,
                    role: agent.role,
                    business: agent.business,
                    permission: agent.permission,
                };
                let key = format!("task:{}:{round}:{position}:{proposals}", Uuid::from(id));
                let (Outcome::Approved(action)
                | Outcome::Asked(action, _)
                | Outcome::Refused(action)) = wish.propose(work, &from, &key, now).await?;
                tasks::asked(work, id, round, position, action, acted.is_some()).await?;
                tasks::change(work, id, round, Change::Wait, now).await?;
                Ok(Next::At(now + SOON))
            }
        }
    }

    /// Ends a task whose agent or checker gave an answer that nothing can be done with.
    async fn give_up(&self, job: &Job, task: &Task) -> Result<(), Error> {
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        if !still_at(&mut work, job, task).await? {
            return Ok(());
        }
        let why = Change::Fail { why: UNUSABLE };
        tasks::change(&mut work, task.id, task.round, why, now).await?;
        jobs::finish(&mut work, job, now).await?;
        Ok(work.commit().await?)
    }

    /// Nobody is at the task any more, and it is looked at again later.
    async fn rest(&self, job: &Job, wait: Duration) -> Result<(), Error> {
        let id = TaskId::from(job.subject);
        let mut work = self.store.begin(self.workspace).await?;
        if let Some(task) = tasks::task(&mut work, id).await? {
            tasks::hold(&mut work, id, task.round).await?;
            if !jobs::is_held(&mut work, job).await? {
                return Ok(());
            }
            if task.at_work.is_some() {
                tasks::at_work(&mut work, id, task.round, None).await?;
            }
        }
        jobs::later(&mut work, job, self.clock.now() + wait).await?;
        Ok(work.commit().await?)
    }
}

async fn checked(
    work: &mut Work,
    task: &Task,
    verdict: &Verdict,
    now: OffsetDateTime,
) -> Result<Next, Error> {
    let (id, round, by) = (task.id, task.round, task.checker);
    let (change, next) = match verdict {
        Verdict::Good => (Change::Finish { by }, Next::Never),
        Verdict::NotGood { why } if task.returned + 1 >= TRIES => {
            (Change::Fail { why }, Next::Never)
        }
        Verdict::NotGood { why } => (Change::Return { by, text: why }, Next::At(now)),
    };
    tasks::change(work, id, round, change, now).await?;
    Ok(next)
}

/// Whether an agent may begin something for this task: it is not stopped, and neither it nor the
/// business is paused.
async fn may_work(work: &mut Work, task: &Task, who: AgentId) -> Result<bool, Error> {
    let Some(agent) = records::agent(work, who).await? else {
        return Ok(false);
    };
    match gate::may_begin(work, agent.team).await {
        Ok(()) => {}
        Err(gate::Error::Stopped) => return Ok(false),
        Err(error) => return Err(error.into()),
    }
    Ok(!records::is_paused(work, who, task.business).await?)
}

/// Holds the task, and says whether it is still where this turn began and still in the hands of this
/// worker.
async fn still_at(work: &mut Work, job: &Job, before: &Task) -> Result<bool, Error> {
    match tasks::hold(work, before.id, before.round).await {
        Err(growthos_store::Error::Database(sqlx::Error::RowNotFound)) => return Ok(false),
        held => held?,
    }
    let now = tasks::task(work, before.id).await?;
    let same = now.is_some_and(|now| now.state == before.state);
    Ok(same && jobs::is_held(work, job).await?)
}

/// Whether the answer itself is why it could not be saved, so that asking for the same again helps
/// nobody. Anything else is a fault of the database, and passes.
fn is_unusable(error: &Error) -> bool {
    let Error::Gate(error) = error else {
        return false;
    };
    match error {
        gate::Error::Store(growthos_store::Error::Database(error)) => {
            error.as_database_error().is_some_and(|error| {
                // A check that failed, or text that Postgres cannot keep.
                error.is_check_violation()
                    || error.code().is_some_and(|code| code.starts_with("22"))
            })
        }
        gate::Error::Payload
        | gate::Error::KindDiffers
        | gate::Error::MixedCurrencies
        | gate::Error::NoQuestion
        | gate::Error::DefaultNeedsYes
        | gate::Error::NeverARule
        | gate::Error::Expired => true,
        _ => false,
    }
}
