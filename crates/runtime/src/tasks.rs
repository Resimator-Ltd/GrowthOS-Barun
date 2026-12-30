//! What agents do: a task, its steps, and the proof that it was done (R-15).
//!
//! What may follow what, and that nothing is done without proof, is kept by the database itself
//! (`migrations/0007_tasks.sql`). A refusal names the constraint.

use growthos_domain::{ActionId, AgentId, AnswerId, BusinessId, Currency, Money, TaskId};
use growthos_store::events::{self, Event};
use growthos_store::jobs::LEASE;
use growthos_store::{Error, Work};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::records::{optional_id, read, unknown};
use crate::still::Upcoming;

/// Where a task is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Running,
    /// For the owner's answer.
    Waiting,
    Done,
    Failed,
    SentBack,
}

impl State {
    pub const ALL: [Self; 5] = [
        Self::Running,
        Self::Waiting,
        Self::Done,
        Self::Failed,
        Self::SentBack,
    ];

    const fn stored(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Done => "done",
            Self::Failed => "failed",
            Self::SentBack => "sent_back",
        }
    }

    pub(crate) fn read(row: &PgRow) -> Result<Self, Error> {
        read(row, "state", Self::ALL, Self::stored)
    }
}

/// Where a step is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Done,
    Doing,
    Next,
}

impl StepState {
    pub const ALL: [Self; 3] = [Self::Done, Self::Doing, Self::Next];

    const fn stored(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Doing => "doing",
            Self::Next => "next",
        }
    }
}

/// What happens to a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change<'a> {
    /// It waits for the owner's answer.
    Wait,
    /// It runs again. After it failed or was sent back this is a new try, which needs new proof.
    GoOn,
    /// It is done, and the checker looked at it. Refused without proof, with a step that is not done,
    /// or when `by` is not the checker.
    Finish {
        by: AgentId,
    },
    Fail {
        why: &'a str,
    },
    /// It fails for a reason that says nothing about the work. What was wrong with that is known again in
    /// the next try.
    GiveUp {
        why: &'a str,
    },
    /// The checker looked at it, and it is not good enough.
    Return {
        by: AgentId,
        text: &'a str,
    },
    /// Done, but not good enough for the owner.
    SendBack {
        text: &'a str,
    },
    /// The owner did not mean to send it back. Too late once the agent started again, which is also
    /// when it thinks about where to start.
    TakeBack,
}

/// What shows that a task was done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proof {
    Number {
        /// Such as "40 of 40".
        value: String,
        /// What it counts.
        label: String,
        /// Where it is from (R-16).
        source: String,
        /// When it was read there (R-17).
        fetched_at: OffsetDateTime,
    },
    Link {
        /// What it opens.
        label: String,
        url: String,
    },
    Picture {
        /// What it shows, for whoever cannot see it.
        alt_text: String,
        url: String,
    },
}

/// A step to plan.
#[derive(Clone, Copy, Debug)]
pub struct NewStep<'a> {
    pub text: &'a str,
    /// In words, such as "Erik, after Maya checks".
    pub who: &'a str,
}

/// A task to start.
#[derive(Clone, Copy, Debug)]
pub struct NewTask<'a> {
    pub agent: AgentId,
    /// Nothing for work that is for no single business.
    pub business: Option<BusinessId>,
    /// Which kind of work it is, such as "ad copy". The agent has a model for each.
    pub kind: &'a str,
    pub title: &'a str,
    pub why: &'a str,
    pub steps: &'a [NewStep<'a>],
}

/// A step as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// Counted from 1.
    pub position: i32,
    pub text: String,
    pub who: String,
    pub state: StepState,
    /// What it found or did, when it is done.
    pub found: Option<String>,
    /// What it asked the gate for last, also in an earlier try.
    pub action: Option<ActionId>,
    /// What it asked for before that, if that was done or may have been.
    pub earlier: Option<ActionId>,
    /// How often it asked, in this try.
    pub proposals: i32,
}

/// A task as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub agent: AgentId,
    pub business: Option<BusinessId>,
    pub checker: AgentId,
    /// Which kind of work it is.
    pub kind: String,
    pub title: String,
    pub why: String,
    pub state: State,
    /// What was wrong, when it failed or was sent back. Known until it is done.
    pub remark: Option<String>,
    /// It failed for a reason that says nothing about the work.
    pub gave_up: bool,
    /// What the owner wrote when sending it back. Known until it is done, also when a try failed since.
    pub owner_said: Option<String>,
    /// The checker, when it was the one who sent it back.
    pub sent_back_by: Option<AgentId>,
    /// How often in a row the checker sent it back.
    pub returned: i32,
    /// The question about the limit of a provider that it waits for, and until when it does nothing else.
    pub limit_action: Option<(ActionId, OffsetDateTime)>,
    /// Who works on it at this moment. The checker too, while it checks.
    pub at_work: Option<AgentId>,
    /// Which try this is, counted from 1.
    pub round: i32,
    pub started_at: OffsetDateTime,
    /// When this try began.
    pub tried_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
    /// Known until it is done or failed, so also while the work goes on.
    pub sent_back_at: Option<OffsetDateTime>,
    pub ai_cost: Money,
    /// How long agents were at it, without the turn that goes on now.
    pub worked: Duration,
    /// Since when `at_work` is at it.
    pub at_work_since: Option<OffsetDateTime>,
    pub steps: Vec<Step>,
    /// Of this try. The proof of an earlier one is kept, and proves nothing now.
    pub proof: Vec<Proof>,
}

impl Task {
    /// Who has to be free before somebody goes on with it.
    #[must_use]
    pub fn upcoming(&self) -> Upcoming {
        let is_open = matches!(self.state, State::Running | State::Waiting);
        let is_done = self.steps.iter().all(|step| step.state == StepState::Done);
        Upcoming {
            agent: self.agent,
            checker: (is_open && is_done).then_some(self.checker),
            business: self.business,
            is_at_work: self.at_work.is_some(),
            is_over: matches!(self.state, State::Done | State::Failed),
        }
    }

    /// How long the agents worked on it until `now`, in whole minutes.
    #[must_use]
    pub fn minutes(&self, now: OffsetDateTime) -> i64 {
        let turn = self.at_work_since.map_or(Duration::ZERO, |since| {
            (now - since).clamp(Duration::ZERO, LEASE)
        });
        (self.worked + turn).whole_minutes()
    }
}

/// Adds the turn that is over at `$at` to the time that agents worked. Whoever was at it for longer than
/// anyone has a job is gone, and nobody knows since when.
macro_rules! turn_is_over {
    ($at:literal) => {
        concat!(
            "worked_ms = worked_ms + (1000 * least(600, greatest(0, extract(epoch from ",
            $at,
            " - at_work_since))))::bigint"
        )
    };
}
const _: () = assert!(LEASE.whole_seconds() == 600);

/// Starts a task. The checker is the one named for the agent.
///
/// # Errors
///
/// Returns an error if the database refuses, for example because the agent is not known here or has
/// nobody who checks its work.
pub async fn start(
    work: &mut Work,
    new: NewTask<'_>,
    now: OffsetDateTime,
) -> Result<TaskId, Error> {
    start_from(work, new, None, now).await
}

/// The task that an answer was turned into. Nothing when it did not start.
pub(crate) async fn from_answer(work: &mut Work, id: AnswerId) -> Result<Option<TaskId>, Error> {
    let found: Option<Uuid> = sqlx::query_scalar("select id from app.tasks where answer_id = $1")
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
    Ok(found.map(TaskId::from))
}

/// As [`start`]. `answer` is what the task was made of. The database takes each only once.
pub(crate) async fn start_from(
    work: &mut Work,
    new: NewTask<'_>,
    answer: Option<AnswerId>,
    now: OffsetDateTime,
) -> Result<TaskId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.tasks (id, agent_id, business_id, title, why, checker_id, started_at, kind,
                                currency, answer_id)
         values ($1, $2, $3, $4, $5, (select checker_id from app.agents where id = $2), $6, $7,
                 coalesce((select currency from app.agents where id = $2), 'EUR'), $8)",
    )
    .bind(id)
    .bind(Uuid::from(new.agent))
    .bind(new.business.map(Uuid::from))
    .bind(new.title)
    .bind(new.why)
    .bind(now)
    .bind(new.kind)
    .bind(answer.map(Uuid::from))
    .execute(work.connection())
    .await?;
    for (position, step) in (1_i32..).zip(new.steps) {
        sqlx::query(
            "insert into app.task_steps (id, task_id, position, text, who)
             values ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(position)
        .bind(step.text)
        .bind(step.who)
        .execute(work.connection())
        .await?;
    }
    let id = id.into();
    tell(work, id).await?;
    Ok(id)
}

/// Holds a task until `work` ends, so that nobody else changes it. Every function that writes does
/// this first. So does whoever calls more than one of them.
///
/// # Errors
///
/// `RowNotFound` if there is no such task, or if `round` is not the try it is in.
pub async fn hold(work: &mut Work, id: TaskId, round: i32) -> Result<(), Error> {
    sqlx::query("select from app.tasks where id = $1 and round = $2 for update")
        .bind(Uuid::from(id))
        .bind(round)
        .fetch_one(work.connection())
        .await?;
    Ok(())
}

/// Tells the open pages that they show an older task. Said more than once before `work` is saved, it is
/// told once.
async fn tell(work: &mut Work, id: TaskId) -> Result<(), Error> {
    events::tell(work, Event::TaskStep(id)).await
}

/// Says that a step is being done, or is to be done.
///
/// # Errors
///
/// Returns an error if there is no such step in this try, if another one is being done, or if the
/// task does not run.
pub async fn mark_step(
    work: &mut Work,
    id: TaskId,
    round: i32,
    position: i32,
    state: StepState,
) -> Result<(), Error> {
    hold(work, id, round).await?;
    let is_news: bool = sqlx::query_scalar(
        "update app.task_steps s set state = $3
           from app.task_steps before
          where s.task_id = $1 and s.position = $2 and before.id = s.id
          returning before.state <> $3",
    )
    .bind(Uuid::from(id))
    .bind(position)
    .bind(state.stored())
    .fetch_one(work.connection())
    .await?;
    // Every look at a task that waits marks its step again.
    if is_news {
        tell(work, id).await
    } else {
        Ok(())
    }
}

/// Says that a step is done, and what it found or did.
///
/// # Errors
///
/// Returns an error if `found` says nothing, if there is no such step in this try, or if the task
/// does not run.
pub async fn finish_step(
    work: &mut Work,
    id: TaskId,
    round: i32,
    position: i32,
    found: &str,
) -> Result<(), Error> {
    hold(work, id, round).await?;
    sqlx::query(
        "update app.task_steps set state = 'done', found = $3
          where task_id = $1 and position = $2 returning id",
    )
    .bind(Uuid::from(id))
    .bind(position)
    .bind(found)
    .fetch_one(work.connection())
    .await?;
    tell(work, id).await
}

/// Says what a step asked the gate for. `keep` when what it asked for before was done, or may have
/// been, so that this stays known too.
///
/// # Errors
///
/// Returns an error if there is no such step in this try, or if the task does not run.
pub async fn asked(
    work: &mut Work,
    id: TaskId,
    round: i32,
    position: i32,
    action: ActionId,
    keep: bool,
) -> Result<(), Error> {
    hold(work, id, round).await?;
    sqlx::query(
        "update app.task_steps
            set action_id = $3, proposals = proposals + 1,
                earlier_action_id = case when $4 then action_id else earlier_action_id end
          where task_id = $1 and position = $2 returning id",
    )
    .bind(Uuid::from(id))
    .bind(position)
    .bind(Uuid::from(action))
    .bind(keep)
    .fetch_one(work.connection())
    .await?;
    Ok(())
}

/// Forgets what the steps from `position` on found, so that they are done again. What they asked the
/// gate for last stays known, because it may have been done.
///
/// # Errors
///
/// Returns an error if the task is not in this try, or does not run.
pub async fn reopen(work: &mut Work, id: TaskId, round: i32, position: i32) -> Result<(), Error> {
    hold(work, id, round).await?;
    sqlx::query(
        "update app.task_steps set state = 'next', found = null, proposals = 0
          where task_id = $1 and position >= $2",
    )
    .bind(Uuid::from(id))
    .bind(position)
    .execute(work.connection())
    .await?;
    tell(work, id).await
}

/// Says who works on a task now, or that nobody does.
///
/// # Errors
///
/// Returns an error if the task is not in this try, or if it is over or waits.
pub async fn at_work(
    work: &mut Work,
    id: TaskId,
    round: i32,
    who: Option<AgentId>,
    now: OffsetDateTime,
) -> Result<(), Error> {
    hold(work, id, round).await?;
    sqlx::query(concat!(
        "update app.tasks
            set ",
        turn_is_over!("$3"),
        ",
                at_work = $2, at_work_since = case when $2 is not null then $3 end
          where id = $1"
    ))
    .bind(Uuid::from(id))
    .bind(who.map(Uuid::from))
    .bind(now)
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Says which question about the limit of a provider a task waits for. It counts until the task or that limit
/// changes, and no longer than `until`, because the limit may have changed in this moment.
pub(crate) async fn wait_for_limit(
    work: &mut Work,
    id: TaskId,
    question: ActionId,
    until: OffsetDateTime,
) -> Result<(), Error> {
    sqlx::query("update app.tasks set limit_action_id = $2, limit_waits_until = $3 where id = $1")
        .bind(Uuid::from(id))
        .bind(Uuid::from(question))
        .bind(until)
        .execute(work.connection())
        .await?;
    Ok(())
}

/// The agents that work on a task at this moment. After a stop they finish what they do and nothing
/// more.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn busy(work: &mut Work) -> Result<Vec<AgentId>, Error> {
    let busy: Vec<Uuid> = sqlx::query_scalar(
        "select distinct at_work from app.tasks where at_work is not null order by at_work",
    )
    .fetch_all(work.connection())
    .await?;
    Ok(busy.into_iter().map(AgentId::from).collect())
}

/// A task that somebody is at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnderWay {
    pub title: String,
    pub business: Option<BusinessId>,
    /// Who does or checks it now.
    pub agent: AgentId,
    pub since: OffsetDateTime,
}

/// The tasks that somebody is at in this moment. The one that was taken up last comes first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn under_way(work: &mut Work) -> Result<Vec<UnderWay>, Error> {
    let rows = sqlx::query(
        "select title, business_id, at_work, coalesce(at_work_since, started_at) as since
           from app.tasks where at_work is not null order by since desc, id desc",
    )
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            Ok(UnderWay {
                title: row.try_get("title")?,
                business: row
                    .try_get::<Option<Uuid>, _>("business_id")?
                    .map(BusinessId::from),
                agent: row.try_get::<Uuid, _>("at_work")?.into(),
                since: row.try_get("since")?,
            })
        })
        .collect()
}

/// Adds proof to a running task, for the try that did the work.
///
/// # Errors
///
/// Returns an error if the task does not run, if this try is over, or if the proof shows nothing, such as a picture
/// without words.
pub async fn prove(work: &mut Work, id: TaskId, round: i32, proof: &Proof) -> Result<(), Error> {
    hold(work, id, round).await?;
    let (kind, value, label, source, fetched_at, url, alt_text) = match proof {
        Proof::Number {
            value,
            label,
            source,
            fetched_at,
        } => (
            "number",
            Some(value),
            Some(label),
            Some(source),
            Some(*fetched_at),
            None,
            None,
        ),
        Proof::Link { label, url } => ("link", None, Some(label), None, None, Some(url), None),
        Proof::Picture { alt_text, url } => {
            ("picture", None, None, None, None, Some(url), Some(alt_text))
        }
    };
    sqlx::query(
        "insert into app.task_proof (id, task_id, round, kind, value, label, source, fetched_at, url,
                                     alt_text)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(id))
    .bind(round)
    .bind(kind)
    .bind(value)
    .bind(label)
    .bind(source)
    .bind(fetched_at)
    .bind(url)
    .bind(alt_text)
    .execute(work.connection())
    .await?;
    tell(work, id).await
}

/// Changes where a task is.
///
/// # Errors
///
/// Returns an error if the task cannot go there from where it is, or would be done without proof or
/// with a step that is not done. `RowNotFound` when it is not where this change starts, not in this
/// try, or not known here.
pub async fn change(
    work: &mut Work,
    id: TaskId,
    round: i32,
    change: Change<'_>,
    now: OffsetDateTime,
) -> Result<(), Error> {
    hold(work, id, round).await?;
    // Where it starts is part of a change: finishing and taking back both end at done, and only the
    // owner takes back what the owner sent back.
    let gives_up = matches!(change, Change::GiveUp { .. });
    let (from, state, remark, by): (&[State], _, _, _) = match change {
        Change::Wait => (&[State::Running], State::Waiting, None, None),
        Change::GoOn => (
            &[State::Waiting, State::Failed, State::SentBack],
            State::Running,
            None,
            None,
        ),
        Change::Finish { by } => (&[State::Running], State::Done, None, Some(by)),
        Change::Fail { why } | Change::GiveUp { why } => {
            (&[State::Running], State::Failed, Some(why), None)
        }
        Change::Return { by, text } => (&[State::Running], State::SentBack, Some(text), Some(by)),
        Change::SendBack { text } => (&[State::Done], State::SentBack, Some(text), None),
        Change::TakeBack => (&[State::SentBack], State::Done, None, None),
    };
    let from: Vec<&str> = from.iter().map(|state| state.stored()).collect();
    // Sending back and taking that back leave the time when the work was finished.
    sqlx::query(concat!(
        "update app.tasks
            set state = $2,
                remark = case when $2 = 'done' then null
                              when gave_up then remark_before
                              else coalesce($3, remark) end,
                gave_up = $7,
                remark_before = case when $7 then remark end,
                finished_at = case when $2 in ('running', 'waiting') then null
                                   when state in ('done', 'sent_back') then finished_at
                                   else $4 end,
                sent_back_at = case when $2 = 'sent_back' then $4
                                    when $2 in ('running', 'waiting') then sent_back_at end,
                sent_back_by = case when $2 = 'sent_back' and state = 'running' then $6
                                    when $2 in ('running', 'waiting') then sent_back_by end,
                checked_by = case when $2 = 'done' and state = 'running' then $6
                                  when $2 in ('done', 'sent_back') and state <> 'running'
                                    then checked_by end,
                owner_said = case when $2 = 'done' then null
                                  when $2 = 'sent_back' and state = 'done' then $3
                                  else owner_said end,
                tried_at = case when $2 = 'running' and state in ('failed', 'sent_back') then $4
                                else tried_at end,
                owner_sent_back = case
                  when $2 = 'sent_back' and state = 'done' then array_append(owner_sent_back, $4)
                  when $2 = 'done' and state = 'sent_back' and sent_back_by is null
                       and cardinality(owner_sent_back) > 0 then trim_array(owner_sent_back, 1)
                  else owner_sent_back end,
                returned = case when $2 = 'sent_back' and state = 'running' then returned + 1
                                when $2 in ('running', 'waiting') then returned
                                else 0 end,
                ",
        turn_is_over!("$4"),
        ",
                at_work_since = null,
                at_work = null,
                limit_action_id = null,
                limit_waits_until = null
          where id = $1 and state = any($5)
            and ($2 <> 'done' or state = 'running' or at_work is null)
          returning id"
    ))
    .bind(Uuid::from(id))
    .bind(state.stored())
    .bind(remark)
    .bind(now)
    .bind(from)
    .bind(by.map(Uuid::from))
    .bind(gives_up)
    .fetch_one(work.connection())
    .await?;
    tell(work, id).await
}

/// A task in a few words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brief {
    pub id: TaskId,
    pub agent: AgentId,
    /// Who checks it, and may have written the remark.
    pub checker: AgentId,
    pub upcoming: Upcoming,
    pub title: String,
    pub state: State,
    pub remark: Option<String>,
    pub started_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
    /// The first of this try.
    pub proof: Option<Proof>,
}

const BRIEF: &str = "select t.id as task_id, t.agent_id, t.checker_id, t.business_id, t.at_work is not null as is_at_work,
        t.state in ('running', 'waiting') and not exists (
          select from app.task_steps s where s.task_id = t.id and s.state <> 'done') as is_checked_next,
        t.title, t.state, t.remark, t.started_at, t.finished_at,
        p.kind, p.value, p.label, p.source, p.fetched_at, p.url, p.alt_text
   from app.tasks t
   left join lateral (select * from app.task_proof p
                       where p.task_id = t.id and p.round = t.round order by p.id limit 1) p on true";

/// From the columns that [`BRIEF`] names so.
pub(crate) fn read_upcoming(row: &PgRow) -> Result<Upcoming, Error> {
    let checker: Uuid = row.try_get("checker_id")?;
    let is_checked_next: bool = row.try_get("is_checked_next")?;
    Ok(Upcoming {
        agent: row.try_get::<Uuid, _>("agent_id")?.into(),
        checker: is_checked_next.then(|| checker.into()),
        business: optional_id(row, "business_id")?,
        is_at_work: row.try_get("is_at_work")?,
        is_over: matches!(State::read(row)?, State::Done | State::Failed),
    })
}

fn read_brief(row: &PgRow) -> Result<Brief, Error> {
    let kind: Option<&str> = row.try_get("kind")?;
    Ok(Brief {
        id: row.try_get::<Uuid, _>("task_id")?.into(),
        agent: row.try_get::<Uuid, _>("agent_id")?.into(),
        checker: row.try_get::<Uuid, _>("checker_id")?.into(),
        upcoming: read_upcoming(row)?,
        title: row.try_get("title")?,
        state: read(row, "state", State::ALL, State::stored)?,
        remark: row.try_get("remark")?,
        started_at: row.try_get("started_at")?,
        finished_at: row.try_get("finished_at")?,
        proof: kind.map(|_| read_proof(row)).transpose()?,
    })
}

/// The tasks for a business that are not finished, or were after `since`. The newest first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn of_business(
    work: &mut Work,
    business: BusinessId,
    since: OffsetDateTime,
) -> Result<Vec<Brief>, Error> {
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{BRIEF} where t.business_id = $1
                   and (t.state in ('running', 'waiting', 'sent_back') or t.finished_at >= $2)
          order by t.started_at desc, t.id desc"
    )))
    .bind(Uuid::from(business))
    .bind(since)
    .fetch_all(work.connection())
    .await?;
    rows.iter().map(read_brief).collect()
}

/// Notes that this task has seen personal data. From then on only models that may see such data go on
/// with it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub(crate) async fn has_seen_personal_data(work: &mut Work, id: TaskId) -> Result<(), Error> {
    sqlx::query(
        "update app.tasks set has_personal_data = true where id = $1 and not has_personal_data",
    )
    .bind(Uuid::from(id))
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Whether this task has seen personal data.
pub(crate) async fn seen_personal_data(work: &mut Work, id: TaskId) -> Result<bool, Error> {
    Ok(
        sqlx::query_scalar("select has_personal_data from app.tasks where id = $1")
            .bind(Uuid::from(id))
            .fetch_one(work.connection())
            .await?,
    )
}

/// What an agent is at: first the task that it does or checks at this moment, then those that it has not
/// finished, the last one first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn unfinished(work: &mut Work, agent: AgentId) -> Result<Vec<Brief>, Error> {
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{BRIEF} where t.at_work = $1
                or (t.agent_id = $1 and t.state in ('running', 'waiting', 'sent_back'))
          order by t.at_work is not distinct from $1 desc, t.started_at desc, t.id desc"
    )))
    .bind(Uuid::from(agent))
    .fetch_all(work.connection())
    .await?;
    rows.iter().map(read_brief).collect()
}

/// The tasks of an agent, the one that began last first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn latest(work: &mut Work, agent: AgentId, count: i64) -> Result<Vec<Brief>, Error> {
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{BRIEF} where t.agent_id = $1 order by t.started_at desc, t.id desc limit $2"
    )))
    .bind(Uuid::from(agent))
    .bind(count)
    .fetch_all(work.connection())
    .await?;
    rows.iter().map(read_brief).collect()
}

/// How many tasks of an agent were done since the month began in Helsinki. Each has proof (R-15).
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn done_this_month(
    work: &mut Work,
    agent: AgentId,
    now: OffsetDateTime,
) -> Result<i64, Error> {
    Ok(sqlx::query_scalar(
        "select count(*) from app.tasks
          where agent_id = $1 and state = 'done'
            and finished_at >= date_trunc('month', $2 at time zone 'Europe/Helsinki')
                               at time zone 'Europe/Helsinki'",
    )
    .bind(Uuid::from(agent))
    .bind(now)
    .fetch_one(work.connection())
    .await?)
}

/// Whether the database takes this as words. Emoji or signs alone say nothing.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn says_something(work: &mut Work, text: &str) -> Result<bool, Error> {
    // It keeps no text with a zero in it.
    if text.contains('\0') {
        return Ok(false);
    }
    Ok(sqlx::query_scalar("select app.says_something($1)")
        .bind(text)
        .fetch_one(work.connection())
        .await?)
}

/// Finds a task with its steps and its proof. Nothing if there is none with this id in this
/// workspace.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn task(work: &mut Work, id: TaskId) -> Result<Option<Task>, Error> {
    let Some(row) = sqlx::query(
        "select agent_id, business_id, checker_id, kind, title, why, state, round, remark, gave_up, started_at,
                coalesce(tried_at, started_at) as tried_at, finished_at, sent_back_at, owner_said, sent_back_by, returned, limit_action_id, limit_waits_until, at_work, ai_cost_cents, currency, worked_ms,
                at_work_since
           from app.tasks where id = $1",
    )
    .bind(Uuid::from(id))
    .fetch_optional(work.connection())
    .await?
    else {
        return Ok(None);
    };
    let round: i32 = row.try_get("round")?;
    let steps = sqlx::query(
        "select position, text, who, state, found, action_id, earlier_action_id, proposals from app.task_steps where task_id = $1
          order by position",
    )
    .bind(Uuid::from(id))
    .fetch_all(work.connection())
    .await?;
    let proof = sqlx::query(
        "select kind, value, label, source, fetched_at, url, alt_text from app.task_proof
          where task_id = $1 and round = $2 order by id",
    )
    .bind(Uuid::from(id))
    .bind(round)
    .fetch_all(work.connection())
    .await?;
    Ok(Some(Task {
        id,
        agent: row.try_get::<Uuid, _>("agent_id")?.into(),
        business: optional_id(&row, "business_id")?,
        checker: row.try_get::<Uuid, _>("checker_id")?.into(),
        kind: row.try_get("kind")?,
        title: row.try_get("title")?,
        why: row.try_get("why")?,
        state: read(&row, "state", State::ALL, State::stored)?,
        remark: row.try_get("remark")?,
        gave_up: row.try_get("gave_up")?,
        owner_said: row.try_get("owner_said")?,
        sent_back_by: optional_id(&row, "sent_back_by")?,
        returned: row.try_get("returned")?,
        limit_action: optional_id(&row, "limit_action_id")?
            .zip(row.try_get::<Option<OffsetDateTime>, _>("limit_waits_until")?),
        at_work: optional_id(&row, "at_work")?,
        round,
        started_at: row.try_get("started_at")?,
        tried_at: row.try_get("tried_at")?,
        finished_at: row.try_get("finished_at")?,
        sent_back_at: row.try_get("sent_back_at")?,
        ai_cost: Money {
            cents: row.try_get("ai_cost_cents")?,
            currency: Currency::parse(row.try_get("currency")?)
                .ok_or_else(|| unknown("currency"))?,
        },
        worked: Duration::milliseconds(row.try_get("worked_ms")?),
        at_work_since: row.try_get("at_work_since")?,
        steps: steps.iter().map(read_step).collect::<Result<_, _>>()?,
        proof: proof.iter().map(read_proof).collect::<Result<_, _>>()?,
    }))
}

fn read_step(row: &PgRow) -> Result<Step, Error> {
    Ok(Step {
        position: row.try_get("position")?,
        text: row.try_get("text")?,
        who: row.try_get("who")?,
        state: read(row, "state", StepState::ALL, StepState::stored)?,
        found: row.try_get("found")?,
        action: optional_id(row, "action_id")?,
        earlier: optional_id(row, "earlier_action_id")?,
        proposals: row.try_get("proposals")?,
    })
}

fn read_proof(row: &PgRow) -> Result<Proof, Error> {
    match row.try_get("kind")? {
        "number" => Ok(Proof::Number {
            value: row.try_get("value")?,
            label: row.try_get("label")?,
            source: row.try_get("source")?,
            fetched_at: row.try_get("fetched_at")?,
        }),
        "link" => Ok(Proof::Link {
            label: row.try_get("label")?,
            url: row.try_get("url")?,
        }),
        "picture" => Ok(Proof::Picture {
            alt_text: row.try_get("alt_text")?,
            url: row.try_get("url")?,
        }),
        _ => Err(unknown("kind")),
    }
}
