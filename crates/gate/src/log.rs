//! The audit log. It only grows: the database refuses anything else.

use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, BusinessId, ChoiceId, FocusId, MemberId, Money, ProviderId};
use growthos_store::Work;
use serde_json::{Value, json};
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

/// What the owner did with an agent. It is no action, so nothing decides about it, but whoever reads the
/// log later has to know what an agent could do then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noted {
    Permission {
        from: Permission,
        to: Permission,
    },
    Paused,
    Resumed,
    /// Other models do one kind of its work.
    Models {
        from: ChoiceId,
        to: ChoiceId,
    },
}

const fn word(permission: Permission) -> &'static str {
    match permission {
        Permission::Suggest => "suggest",
        Permission::Ask => "ask",
        Permission::ActAndReport => "report",
        Permission::Act => "act",
    }
}

/// Writes into the log what the owner did with an agent. Saved together with it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn note(
    work: &mut Work,
    member: MemberId,
    agent: AgentId,
    what: Noted,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let agent = Uuid::from(agent);
    let (event, detail) = match what {
        Noted::Permission { from, to } => (
            "permission_changed",
            json!({ "agent": agent, "from": word(from), "to": word(to) }),
        ),
        Noted::Paused => ("agent_paused", json!({ "agent": agent })),
        Noted::Resumed => ("agent_resumed", json!({ "agent": agent })),
        Noted::Models { from, to } => (
            "models_changed",
            json!({ "agent": agent, "from": Uuid::from(from), "to": Uuid::from(to) }),
        ),
    };
    let owner = Actor::Owner(member.into());
    write(work, now, owner, event, None, &detail).await
}

/// Something that the owner does with a whole business, which goes into the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotedBusiness {
    Paused,
    Resumed,
    /// Whoever works for it reads what comes first.
    FocusSet(FocusId),
    FocusUndone(FocusId),
}

/// Writes into the log what the owner did with a business. Saved together with it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn note_business(
    work: &mut Work,
    member: MemberId,
    business: BusinessId,
    what: NotedBusiness,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let business = Uuid::from(business);
    let of_focus = |id: FocusId| json!({ "business": business, "focus": Uuid::from(id) });
    let (event, detail) = match what {
        NotedBusiness::Paused => ("business_paused", json!({ "business": business })),
        NotedBusiness::Resumed => ("business_resumed", json!({ "business": business })),
        NotedBusiness::FocusSet(id) => ("focus_set", of_focus(id)),
        NotedBusiness::FocusUndone(id) => ("focus_undone", of_focus(id)),
    };
    let owner = Actor::Owner(member.into());
    write(work, now, owner, event, None, &detail).await
}

/// Writes into the log that the owner connected a provider of models with its key, which is the yes itself (F74). The
/// key is not in it, nor anything about it. Saved together with it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn note_provider_connected(
    work: &mut Work,
    member: MemberId,
    provider: ProviderId,
    now: OffsetDateTime,
) -> Result<(), Error> {
    of_provider(work, "provider_connected", member, provider, now).await
}

/// Writes into the log that the owner put another key in the place of the one that a provider had, which is the yes
/// itself (F74). Neither key is in it, nor anything about them. Saved together with it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn note_provider_key_replaced(
    work: &mut Work,
    member: MemberId,
    provider: ProviderId,
    now: OffsetDateTime,
) -> Result<(), Error> {
    of_provider(work, "provider_key_replaced", member, provider, now).await
}

async fn of_provider(
    work: &mut Work,
    event: &str,
    member: MemberId,
    provider: ProviderId,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let detail = json!({ "provider": Uuid::from(provider) });
    write(work, now, Actor::Owner(member.into()), event, None, &detail).await
}

/// Writes into the log that the owner set the monthly limit of a provider, which is the yes itself (F74).
/// Nothing for `from` when it had none. Saved together with it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn note_provider_limit(
    work: &mut Work,
    member: MemberId,
    provider: ProviderId,
    (from, to): (Option<Money>, Money),
    now: OffsetDateTime,
) -> Result<(), Error> {
    let amount =
        |money: Money| json!({ "cents": money.cents, "currency": money.currency.to_string() });
    let detail = json!({
        "provider": Uuid::from(provider), "from": from.map(amount), "to": amount(to),
    });
    let owner = Actor::Owner(member.into());
    write(work, now, owner, "provider_limit_changed", None, &detail).await
}
