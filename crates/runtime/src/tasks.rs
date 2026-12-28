//! What agents do: a task, its steps, and the proof that it was done (R-15).
//!
//! What may follow what, and that nothing is done without proof, is kept by the database itself
//! (`migrations/0007_tasks.sql`). A refusal names the constraint.

use growthos_domain::{AgentId, BusinessId, Currency, Money, TaskId};
use growthos_store::{Error, Work};
use sqlx::Row;
use sqlx::postgres::PgRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::records::{optional_id, read, unknown};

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
    /// It is done. Refused without proof, or with a step that is not done.
    Finish,
    Fail {
        why: &'a str,
    },
    /// Done, but not good enough.
    SendBack {
        text: &'a str,
    },
    /// The owner did not mean to send it back. Too late once the agent started again.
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
}

/// A task as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: TaskId,
    pub agent: AgentId,
    pub business: Option<BusinessId>,
    pub checker: AgentId,
    pub title: String,
    pub why: String,
    pub state: State,
    /// What was wrong, when it failed or was sent back. Known until it is done.
    pub remark: Option<String>,
    /// Which try this is, counted from 1.
    pub round: i32,
    pub started_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
    /// Known until it is done or failed, so also while the work goes on.
    pub sent_back_at: Option<OffsetDateTime>,
    pub ai_cost: Money,
    pub minutes: i32,
    pub steps: Vec<Step>,
    /// Of this try. The proof of an earlier one is kept, and proves nothing now.
    pub proof: Vec<Proof>,
}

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
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.tasks (id, agent_id, business_id, title, why, checker_id, started_at)
         values ($1, $2, $3, $4, $5, (select checker_id from app.agents where id = $2), $6)",
    )
    .bind(id)
    .bind(Uuid::from(new.agent))
    .bind(new.business.map(Uuid::from))
    .bind(new.title)
    .bind(new.why)
    .bind(now)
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
    Ok(id.into())
}

/// Says where a step is.
///
/// # Errors
///
/// Returns an error if there is no such step, if another one is being done, or if the task does not
/// run.
pub async fn mark_step(
    work: &mut Work,
    id: TaskId,
    position: i32,
    state: StepState,
) -> Result<(), Error> {
    sqlx::query(
        "update app.task_steps set state = $3 where task_id = $1 and position = $2 returning id",
    )
    .bind(Uuid::from(id))
    .bind(position)
    .bind(state.stored())
    .fetch_one(work.connection())
    .await?;
    Ok(())
}

/// Adds proof to a running task, for the try that did the work.
///
/// # Errors
///
/// Returns an error if the task does not run, if this try is over, or if the proof shows nothing, such as a picture
/// without words.
pub async fn prove(work: &mut Work, id: TaskId, round: i32, proof: &Proof) -> Result<(), Error> {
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
    Ok(())
}

/// Changes where a task is.
///
/// # Errors
///
/// Returns an error if the task cannot go there from where it is, or would be done without proof or
/// with a step that is not done. `RowNotFound` when it is not where this change starts, or not known
/// here.
pub async fn change(
    work: &mut Work,
    id: TaskId,
    change: Change<'_>,
    now: OffsetDateTime,
) -> Result<(), Error> {
    // Where it starts is part of a change: finishing and taking back both end at done, and only the
    // owner takes back what the owner sent back.
    let (from, state, remark): (&[State], _, _) = match change {
        Change::Wait => (&[State::Running], State::Waiting, None),
        Change::GoOn => (
            &[State::Waiting, State::Failed, State::SentBack],
            State::Running,
            None,
        ),
        Change::Finish => (&[State::Running], State::Done, None),
        Change::Fail { why } => (&[State::Running], State::Failed, Some(why)),
        Change::SendBack { text } => (&[State::Done], State::SentBack, Some(text)),
        Change::TakeBack => (&[State::SentBack], State::Done, None),
    };
    let from: Vec<&str> = from.iter().map(|state| state.stored()).collect();
    // Sending back and taking that back leave the time when the work was finished.
    sqlx::query(
        "update app.tasks
            set state = $2,
                remark = case when $2 = 'done' then null else coalesce($3, remark) end,
                finished_at = case when $2 in ('running', 'waiting') then null
                                   when state in ('done', 'sent_back') then finished_at
                                   else $4 end,
                sent_back_at = case when $2 = 'sent_back' then $4
                                    when $2 in ('running', 'waiting') then sent_back_at end
          where id = $1 and state = any($5)
          returning id",
    )
    .bind(Uuid::from(id))
    .bind(state.stored())
    .bind(remark)
    .bind(now)
    .bind(from)
    .fetch_one(work.connection())
    .await?;
    Ok(())
}

/// Finds a task with its steps and its proof. Nothing if there is none with this id in this
/// workspace.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn task(work: &mut Work, id: TaskId) -> Result<Option<Task>, Error> {
    let Some(row) = sqlx::query(
        "select agent_id, business_id, checker_id, title, why, state, round, remark, started_at,
                finished_at, sent_back_at, ai_cost_cents, currency, minutes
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
        "select position, text, who, state from app.task_steps where task_id = $1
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
        title: row.try_get("title")?,
        why: row.try_get("why")?,
        state: read(&row, "state", State::ALL, State::stored)?,
        remark: row.try_get("remark")?,
        round,
        started_at: row.try_get("started_at")?,
        finished_at: row.try_get("finished_at")?,
        sent_back_at: row.try_get("sent_back_at")?,
        ai_cost: Money {
            cents: row.try_get("ai_cost_cents")?,
            currency: Currency::parse(row.try_get("currency")?)
                .ok_or_else(|| unknown("currency"))?,
        },
        minutes: row.try_get("minutes")?,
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
