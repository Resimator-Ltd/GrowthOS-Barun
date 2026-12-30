//! What a business wants to reach, what its teams work on, and what went well and wrong.
//!
//! Everything works inside a [`Work`], so that it is saved together with what the caller does.

use growthos_domain::{AgentId, BusinessId, GoalId, TaskId, TeamId};
use growthos_store::{Error, Work};
use sqlx::Row;
use sqlx::postgres::PgRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::records::optional_id;
use crate::still::Upcoming;
use crate::tasks::{State, read_upcoming};

/// So many of what went well are shown for a team, and as many of what went wrong.
const SHOWN: i64 = 3;

/// A goal to set.
#[derive(Clone, Copy, Debug)]
pub struct NewGoal<'a> {
    pub business: BusinessId,
    /// Nothing for the goal of the whole business.
    pub team: Option<TeamId>,
    pub text: &'a str,
    pub target: i32,
    /// The agent that sets it. Nothing for the owner.
    pub by: Option<AgentId>,
}

/// The goal that counts now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub id: GoalId,
    /// Nothing for the goal of the whole business.
    pub team: Option<TeamId>,
    pub text: String,
    pub target: i32,
    /// Nothing until something measured it.
    pub reached: Option<Reached>,
}

/// How far a goal is, who says so and when that was (R-17).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    pub amount: i32,
    pub source: String,
    pub at: OffsetDateTime,
}

/// Something that went wrong.
#[derive(Clone, Copy, Debug)]
pub struct Miss<'a> {
    pub business: BusinessId,
    pub team: TeamId,
    pub text: &'a str,
    pub learned: Option<&'a str>,
    /// The work that it came from.
    pub task: Option<TaskId>,
}

/// What came of the work of a team.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub team: TeamId,
    pub went_well: bool,
    pub text: String,
    pub learned: Option<String>,
    /// Always there for what went well, and then done with proof.
    pub task: Option<TaskId>,
    pub at: OffsetDateTime,
}

/// A task that is in the plan of today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub id: TaskId,
    pub title: String,
    pub state: State,
    pub upcoming: Upcoming,
    pub agent: AgentId,
    pub team: TeamId,
}

/// What was done for a business in a week.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Week {
    /// Every task that is done has proof (R-15).
    pub done: i64,
    pub sent_back_by_owner: i64,
}

/// Sets a goal in the place of the one before, which is kept. How far the business is stays known while
/// the words are the same, because then the same thing is counted. The same goal again changes nothing.
///
/// # Errors
///
/// Returns an error if there is no such business, or if the database refuses the words or the target.
pub async fn set_goal(work: &mut Work, new: NewGoal<'_>, now: OffsetDateTime) -> Result<(), Error> {
    // Two windows at once would both put a goal in the same place.
    sqlx::query(
        "select pg_advisory_xact_lock(
                  hashtextextended('goal ' || app.current_workspace() || ' ' || $1::text, 0))",
    )
    .bind(Uuid::from(new.business))
    .execute(work.connection())
    .await?;
    let before = goals(work, new.business).await?;
    let before = before.into_iter().find(|goal| goal.team == new.team);
    if let Some(goal) = &before {
        if goal.text == new.text && goal.target == new.target {
            return Ok(());
        }
        sqlx::query("update app.goals set replaced_at = $2 where id = $1")
            .bind(Uuid::from(goal.id))
            .bind(now)
            .execute(work.connection())
            .await?;
    }
    let reached = before
        .filter(|goal| goal.text == new.text)
        .and_then(|goal| goal.reached);
    sqlx::query(
        "insert into app.goals (id, business_id, team_id, text, target, reached, reached_source,
                                reached_at, set_at, set_by)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(new.business))
    .bind(new.team.map(Uuid::from))
    .bind(new.text)
    .bind(new.target)
    .bind(reached.as_ref().map(|reached| reached.amount))
    .bind(reached.as_ref().map(|reached| &reached.source))
    .bind(reached.as_ref().map(|reached| reached.at))
    .bind(now)
    .bind(new.by.map(Uuid::from))
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Says how far a goal is. Says no when it does not count any more.
///
/// # Errors
///
/// Returns an error if the database refuses the amount or the source.
pub async fn measure(work: &mut Work, goal: GoalId, reached: &Reached) -> Result<bool, Error> {
    let measured = sqlx::query(
        "update app.goals set reached = $2, reached_source = $3, reached_at = $4
          where id = $1 and replaced_at is null",
    )
    .bind(Uuid::from(goal))
    .bind(reached.amount)
    .bind(&reached.source)
    .bind(reached.at)
    .execute(work.connection())
    .await?;
    Ok(measured.rows_affected() == 1)
}

/// The goals of a business that count now, its own first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn goals(work: &mut Work, business: BusinessId) -> Result<Vec<Goal>, Error> {
    let rows = sqlx::query(
        "select id, team_id, text, target, reached, reached_source, reached_at from app.goals
          where business_id = $1 and replaced_at is null order by team_id nulls first",
    )
    .bind(Uuid::from(business))
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            let amount: Option<i32> = row.try_get("reached")?;
            Ok(Goal {
                id: row.try_get::<Uuid, _>("id")?.into(),
                team: optional_id(row, "team_id")?,
                text: row.try_get("text")?,
                target: row.try_get("target")?,
                reached: amount.map(|amount| reached(row, amount)).transpose()?,
            })
        })
        .collect()
}

fn reached(row: &PgRow, amount: i32) -> Result<Reached, Error> {
    Ok(Reached {
        amount,
        source: row.try_get("reached_source")?,
        at: row.try_get("reached_at")?,
    })
}

/// Keeps what went well with this try of a task, once. Says no when the task is not done, because then
/// nothing proves it, when it is for no business, or when its agent works for another one since.
///
/// # Errors
///
/// Returns an error if the database refuses the words.
pub async fn went_well(
    work: &mut Work,
    task: TaskId,
    text: &str,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    let kept: Option<bool> = sqlx::query_scalar(
        "with done as (
           select t.id, t.round, t.business_id, a.team_id
             from app.tasks t join app.agents a on a.id = t.agent_id
                             join app.teams m on m.id = a.team_id
            where t.id = $2 and t.state = 'done'
              and t.business_id = coalesce(m.business_id, t.business_id)
         ), kept as (
           insert into app.results (id, business_id, team_id, went_well, text, task_id, round, at)
           select $1, business_id, team_id, true, $3, id, round, $4 from done
           on conflict (workspace_id, task_id, round, md5(text)) where went_well do nothing
         )
         select true from done",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(task))
    .bind(text)
    .bind(now)
    .fetch_optional(work.connection())
    .await?;
    Ok(kept.is_some())
}

/// Keeps what went wrong, and what it taught.
///
/// # Errors
///
/// Returns an error if the business, the team or the task is not there, or if the database refuses the words.
pub async fn went_wrong(work: &mut Work, miss: Miss<'_>, now: OffsetDateTime) -> Result<(), Error> {
    sqlx::query(
        "insert into app.results (id, business_id, team_id, went_well, text, learned, task_id, at)
         values ($1, $2, $3, false, $4, $5, $6, $7)",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(miss.business))
    .bind(Uuid::from(miss.team))
    .bind(miss.text)
    .bind(miss.learned)
    .bind(miss.task.map(Uuid::from))
    .bind(now)
    .execute(work.connection())
    .await?;
    Ok(())
}

/// The last things that went well and wrong in each team of a business, the newest first. What went well
/// with a try that the owner sent back is not among them, also when a later try is done.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn outcomes(work: &mut Work, business: BusinessId) -> Result<Vec<Outcome>, Error> {
    let rows = sqlx::query(
        "select team_id, went_well, text, learned, task_id, at
           from (select r.*, row_number() over (partition by r.team_id, r.went_well
                                                order by r.at desc, r.id desc) as place
                   from app.results r left join app.tasks t on t.id = r.task_id
                  where r.business_id = $1 and (not r.went_well or (t.state = 'done' and t.round = r.round))) r
          where place <= $2 order by at desc, id desc",
    )
    .bind(Uuid::from(business))
    .bind(SHOWN)
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            Ok(Outcome {
                team: row.try_get::<Uuid, _>("team_id")?.into(),
                went_well: row.try_get("went_well")?,
                text: row.try_get("text")?,
                learned: row.try_get("learned")?,
                task: optional_id(row, "task_id")?,
                at: row.try_get("at")?,
            })
        })
        .collect()
}

/// The work for a business that is not over, and what ended since the day began in Helsinki. What is not
/// over comes first, and what began last first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn today(
    work: &mut Work,
    business: BusinessId,
    now: OffsetDateTime,
) -> Result<Vec<Planned>, Error> {
    let rows = sqlx::query(
        "select t.id, t.title, t.state, t.at_work is not null as is_at_work, t.agent_id, a.team_id,
                t.checker_id, t.business_id,
                t.state in ('running', 'waiting') and not exists (
                  select from app.task_steps s where s.task_id = t.id and s.state <> 'done') as is_checked_next
           from app.tasks t join app.agents a on a.id = t.agent_id
          where t.business_id = $1
            and (t.state in ('running', 'waiting', 'sent_back')
                 or t.finished_at >= date_trunc('day', $2 at time zone 'Europe/Helsinki')
                                     at time zone 'Europe/Helsinki')
          order by t.state in ('done', 'failed'), t.started_at desc, t.id desc",
    )
    .bind(Uuid::from(business))
    .bind(now)
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            Ok(Planned {
                id: row.try_get::<Uuid, _>("id")?.into(),
                title: row.try_get("title")?,
                state: State::read(row)?,
                upcoming: read_upcoming(row)?,
                agent: row.try_get::<Uuid, _>("agent_id")?.into(),
                team: row.try_get::<Uuid, _>("team_id")?.into(),
            })
        })
        .collect()
}

/// What was done for a business since Monday in Helsinki.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn this_week(
    work: &mut Work,
    business: BusinessId,
    now: OffsetDateTime,
) -> Result<Week, Error> {
    let (done, sent_back_by_owner) = sqlx::query_as(
        "with week as (select date_trunc('week', $2 at time zone 'Europe/Helsinki')
                              at time zone 'Europe/Helsinki' as began)
         select count(*) filter (where t.state = 'done' and t.finished_at >= week.began),
                coalesce(sum((select count(*) from unnest(t.owner_sent_back) as at
                               where at >= week.began)), 0)::bigint
           from app.tasks t cross join week where t.business_id = $1",
    )
    .bind(Uuid::from(business))
    .bind(now)
    .fetch_one(work.connection())
    .await?;
    Ok(Week {
        done,
        sent_back_by_owner,
    })
}
