//! The only way from a stored yes to an action that runs.

use growthos_domain::{ActionId, WorkspaceId};
use growthos_store::Store;
use serde_json::json;
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::{Action, Prepared, Stored, hash};
use crate::log::{self, Actor};
use crate::{Approved, Error, question};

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
    let id = Uuid::from(action);
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {}, a.state, a.run_after from app.actions a where a.id = $1 for update",
        Stored::COLUMNS
    )))
    .bind(id)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    if row.try_get::<&str, _>("state")? != "approved" {
        return Err(Error::NotApproved);
    }
    let (approved, valid_until): (Vec<u8>, OffsetDateTime) = sqlx::query_as(
        "select payload_hash, valid_until from app.approvals
              where action_id = $1 and taken_back_at is null",
    )
    .bind(id)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::NotApproved)?;
    if row.try_get::<OffsetDateTime, _>("run_after")? > now {
        return Err(Error::TooEarly);
    }
    if valid_until <= now {
        return Err(Error::TooLate);
    }
    let stored = Stored::read(&row)?;
    let is_now = match question::about(&mut work, &stored).await? {
        Some(question) => question.hash,
        None => hash(&stored)?,
    };
    if is_now != approved || stored.facts.kind != A::KIND {
        return Err(Error::Changed);
    }
    let action: A = serde_json::from_str(&stored.facts.payload)?;
    // Written down again it must be the same. Otherwise the program has another idea of this action
    // than when the owner was asked, for example that it is ordinary or costs nothing.
    if Prepared::new(&action)?.facts != stored.facts {
        return Err(Error::Changed);
    }
    sqlx::query("update app.actions set state = 'running', ran_at = $2 where id = $1")
        .bind(id)
        .bind(now)
        .execute(work.connection())
        .await?;
    log::write(&mut work, now, Actor::System, "started", id, &json!({})).await?;
    work.commit().await?;
    Ok(Approved::new(action))
}
