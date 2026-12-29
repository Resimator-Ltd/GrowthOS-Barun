//! The only way from a stored yes to an action that runs, and what became of it.

use growthos_domain::{ActionId, AgentId, WorkspaceId};
use growthos_store::jobs::LEASE;
use growthos_store::{Store, Work};
use serde_json::json;
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::{Action, Prepared, Stored, hash, stored};
use crate::later::give_up;
use crate::log::{self, Actor};
use crate::{Approved, Error, question, stop};

/// Taking back an action that was done. A service that can do so [does](Approved) this too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reversal<A>(pub A);

/// What is needed to know who runs an action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Look {
    /// What it is stored as.
    pub kind: String,
    pub agent: AgentId,
    /// Whether it takes another one back.
    pub reversal: bool,
}

/// Looks at an action.
///
/// # Errors
///
/// There is no such action.
pub async fn look(work: &mut Work, action: ActionId) -> Result<Look, Error> {
    let (kind, agent, reversal): (String, Uuid, bool) = sqlx::query_as(
        "select kind, agent_id, reverses_action_id is not null from app.actions where id = $1",
    )
    .bind(Uuid::from(action))
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    Ok(Look {
        kind,
        agent: agent.into(),
        reversal,
    })
}

/// Hands out an approved action, once. That it was handed out is saved before this returns, so a
/// second try finds it gone, also after a crash.
///
/// # Errors
///
/// There is no yes that counts now, or what is stored is not what the yes was given to.
pub async fn start<A: Action>(
    store: &Store,
    workspace: WorkspaceId,
    action: ActionId,
    now: OffsetDateTime,
) -> Result<Approved<A>, Error> {
    let mut work = store.begin(workspace).await?;
    let held = hold(&mut work, action, now).await?;
    // Otherwise the program would do it a second time instead of taking it back.
    if held.reverses.is_some() {
        return Err(Error::Changed);
    }
    if held.too_late {
        return Err(Error::TooLate);
    }
    // After an undo it may be approved again. It then waits until it was really taken back.
    let not_reversed: Vec<String> = sqlx::query_scalar(
        "select state from app.actions where reverses_action_id = $1 and state <> 'done'",
    )
    .bind(held.stored.id)
    .fetch_all(work.connection())
    .await?;
    if not_reversed
        .iter()
        .any(|state| !matches!(state.as_str(), "approved" | "running"))
    {
        return Err(Error::StillThere);
    }
    if !not_reversed.is_empty() {
        return Err(Error::TooEarly);
    }
    let is_now = match question::about(&mut work, &held.stored).await? {
        Some(question) => question.hash,
        None => hash(&held.stored)?,
    };
    if is_now != held.approved {
        return Err(Error::Changed);
    }
    let action = read(&held.stored)?;
    run(work, held.stored.id, now).await?;
    Ok(Approved::new(action))
}

/// Hands out the approval to take back what an action did, once. It does not become too old: the
/// owner was told that it is undone.
///
/// # Errors
///
/// As [`start`].
pub async fn start_reversal<A: Action>(
    store: &Store,
    workspace: WorkspaceId,
    reversal: ActionId,
    now: OffsetDateTime,
) -> Result<Approved<Reversal<A>>, Error> {
    let mut work = store.begin(workspace).await?;
    let held = hold(&mut work, reversal, now).await?;
    let of = held.reverses.ok_or(Error::Changed)?;
    if hash(&(&held.stored, of))? != held.approved {
        return Err(Error::Changed);
    }
    let done = stored(&mut work, of).await?;
    if done.facts.payload != held.stored.facts.payload {
        return Err(Error::Changed);
    }
    let action = read(&done)?;
    run(work, held.stored.id, now).await?;
    Ok(Approved::new(Reversal(action)))
}

/// Gives up an approved action that cannot be carried out, and logs why. Only one that could start
/// now: what was undone meanwhile is a question again, and is not touched.
///
/// # Errors
///
/// There is no yes that counts now, its time has not come, or its team is stopped.
pub async fn give_up_due(
    work: &mut Work,
    action: ActionId,
    why: &str,
    now: OffsetDateTime,
) -> Result<(), Error> {
    hold(work, action, now).await?;
    give_up(work, action, why, now).await
}

/// An action with a yes, held until the work ends.
struct Held {
    stored: Stored,
    reverses: Option<Uuid>,
    /// The hash of what the yes was given to.
    approved: Vec<u8>,
    /// The yes is too old, or it came from a rule that was taken back since.
    too_late: bool,
}

async fn hold(work: &mut Work, action: ActionId, now: OffsetDateTime) -> Result<Held, Error> {
    stop::hold_one(work).await?;
    let id = Uuid::from(action);
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {}, a.state, a.run_after, a.reverses_action_id
           from app.actions a where a.id = $1 for update",
        Stored::COLUMNS
    )))
    .bind(id)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    if row.try_get::<&str, _>("state")? != "approved" {
        return Err(Error::NotApproved);
    }
    let stored = Stored::read(&row)?;
    if stop::is_stopped(work, stored.from.team).await? {
        return Err(Error::Stopped);
    }
    // Held until this is saved, so that the owner never reads that a rule has ended while something still
    // starts by it.
    let rule_ended: Option<bool> = sqlx::query_scalar(
        "select r.revoked_at is not null
           from app.standing_rules r join app.approvals p on p.standing_rule_id = r.id
          where p.action_id = $1 and p.taken_back_at is null for share of r",
    )
    .bind(id)
    .fetch_optional(work.connection())
    .await?;
    let (approved, too_old): (Vec<u8>, bool) = sqlx::query_as(
        "select payload_hash, valid_until <= $2 from app.approvals
          where action_id = $1 and taken_back_at is null",
    )
    .bind(id)
    .bind(now)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::NotApproved)?;
    if row.try_get::<OffsetDateTime, _>("run_after")? > now {
        return Err(Error::TooEarly);
    }
    Ok(Held {
        stored,
        reverses: row.try_get("reverses_action_id")?,
        approved,
        too_late: too_old || rule_ended == Some(true),
    })
}

fn read<A: Action>(stored: &Stored) -> Result<A, Error> {
    if stored.facts.kind != A::KIND {
        return Err(Error::Changed);
    }
    let action: A = serde_json::from_str(&stored.facts.payload)?;
    // Written down again it must be the same. Otherwise the program has another idea of this action
    // than when the owner was asked, for example that it is ordinary or costs nothing.
    if Prepared::new(&action)?.facts != stored.facts {
        return Err(Error::Changed);
    }
    Ok(action)
}

async fn run(mut work: Work, id: Uuid, now: OffsetDateTime) -> Result<(), Error> {
    sqlx::query(
        "update app.actions set state = 'running', ran_at = $2, finished_at = null where id = $1",
    )
    .bind(id)
    .bind(now)
    .execute(work.connection())
    .await?;
    log::write(&mut work, now, Actor::System, "started", id, &json!({})).await?;
    Ok(work.commit().await?)
}

/// How an action that was started ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    Done,
    /// It is certain that nothing was done.
    Failed,
    /// Nobody knows whether it was done. It never starts again by itself, because it could then
    /// happen twice.
    Lost,
}

/// Says how an action that was started ended. The news may come late, after it was thought lost.
///
/// # Errors
///
/// It was not running.
pub async fn finish(
    work: &mut Work,
    action: ActionId,
    how: Ended,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let state = match how {
        Ended::Done => "done",
        Ended::Failed => "failed",
        Ended::Lost => "lost",
    };
    end(work, action, state, now).await
}

/// Looks whether whoever ran an action is gone, because it runs for longer than anyone has a job.
/// Then nobody knows whether it was done.
///
/// # Errors
///
/// It is not running, or somebody may still be at it.
pub async fn lost(work: &mut Work, action: ActionId, now: OffsetDateTime) -> Result<(), Error> {
    let ran_at: OffsetDateTime = sqlx::query_scalar(
        "select ran_at from app.actions where id = $1 and state = 'running' for update",
    )
    .bind(Uuid::from(action))
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::NotApproved)?;
    if ran_at + LEASE > now {
        return Err(Error::TooEarly);
    }
    finish(work, action, Ended::Lost, now).await
}

async fn end(
    work: &mut Work,
    action: ActionId,
    state: &str,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let id = Uuid::from(action);
    let ended = sqlx::query(
        "update app.actions set state = $2, finished_at = $3
          where id = $1 and state in ('running', 'lost') and state <> $2",
    )
    .bind(id)
    .bind(state)
    .bind(now)
    .execute(work.connection())
    .await?;
    if ended.rows_affected() == 0 {
        return Err(Error::NotApproved);
    }
    log::write(work, now, Actor::System, state, id, &json!({})).await
}
