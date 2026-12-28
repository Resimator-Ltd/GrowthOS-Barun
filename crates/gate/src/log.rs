//! The audit log. It only grows: the database refuses anything else.

use growthos_store::Work;
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::Error;

/// Who did it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Actor {
    Owner(Uuid),
    Agent(Uuid),
    System,
}

pub(crate) async fn write(
    work: &mut Work,
    at: OffsetDateTime,
    actor: Actor,
    event: &str,
    action: impl Into<Option<Uuid>>,
    detail: &Value,
) -> Result<(), Error> {
    let (actor, id) = match actor {
        Actor::Owner(id) => ("owner", Some(id)),
        Actor::Agent(id) => ("agent", Some(id)),
        Actor::System => ("system", None),
    };
    sqlx::query(
        "insert into app.audit_log (id, at, actor, actor_id, event, action_id, detail)
         values ($1, $2, $3, $4, $5, $6, $7::text::json)",
    )
    .bind(Uuid::now_v7())
    .bind(at)
    .bind(actor)
    .bind(id)
    .bind(event)
    .bind(action.into())
    .bind(detail.to_string())
    .execute(work.connection())
    .await?;
    Ok(())
}
