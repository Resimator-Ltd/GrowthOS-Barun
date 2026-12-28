//! What becomes of a question or an action when time passes.

use growthos_domain::gate::Permission;
use growthos_domain::{ActionId, AgentId, QuestionId};
use growthos_store::Work;
use growthos_store::events::{self, Event};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::stored;
use crate::log::{self, Actor};
use crate::propose::{Proposer, rules, settle};
use crate::{Error, Outcome, question, stop};

/// Who asked a question.
///
/// # Errors
///
/// There is no such question.
pub async fn asked_by(work: &mut Work, question: QuestionId) -> Result<AgentId, Error> {
    sqlx::query_scalar::<_, Uuid>(
        "select a.agent_id from app.questions q join app.actions a on a.id = q.action_id
          where q.id = $1",
    )
    .bind(Uuid::from(question))
    .fetch_optional(work.connection())
    .await?
    .map(AgentId::from)
    .ok_or(Error::Unknown)
}

/// Ends a question that got no answer in time. What it said happens with no answer now does, if the
/// agent may still do that by its `permission` level, and nothing else (R-07).
///
/// # Errors
///
/// It is not open, or its deadline has not passed. One without a deadline never ends, and none ends
/// while its team is stopped (F15).
pub async fn expire(
    work: &mut Work,
    question: QuestionId,
    permission: Permission,
    now: OffsetDateTime,
) -> Result<Outcome, Error> {
    stop::hold_one(work).await?;
    let action = question::action_of(work, question).await?;
    let asked = stored(work, action).await?;
    let read = question::about(work, &asked).await?.ok_or(Error::Unknown)?;
    if read.id() != Uuid::from(question) || read.state != "open" {
        return Err(Error::NotOpen);
    }
    if read.expires_at.is_none_or(|at| at > now) {
        return Err(Error::TooEarly);
    }
    if stop::is_stopped(work, asked.from.team).await? {
        return Err(Error::Stopped);
    }
    sqlx::query("update app.questions set state = 'expired' where id = $1")
        .bind(Uuid::from(question))
        .execute(work.connection())
        .await?;
    sqlx::query("update app.actions set state = 'refused' where id = $1")
        .bind(action)
        .execute(work.connection())
        .await?;
    let then = read.no_answer_action();
    let detail = json!({ "question": Uuid::from(question), "then": then });
    log::write(work, now, Actor::System, "expired", action, &detail).await?;
    events::tell(work, Event::QuestionAnswered(question)).await?;
    let Some(then) = then else {
        return Ok(Outcome::Refused(asked.action()));
    };
    let then = stored(work, then).await?;
    // Only what the owner was shown may happen without an answer.
    if read.hash != read.asked_hash {
        give_up(work, then.action(), "changed", now).await?;
        return Ok(Outcome::Refused(asked.action()));
    }
    let proposer = Proposer::of(&then, permission);
    if settle(work, &proposer, &then, &[], now).await? {
        return Ok(Outcome::Approved(then.action()));
    }
    give_up(work, then.action(), "not_allowed", now).await?;
    Ok(Outcome::Refused(asked.action()))
}

/// Asks again about an action whose yes has become too old (F13). What the agent may do alone is
/// decided again instead.
///
/// # Errors
///
/// There is no yes, or it still counts.
pub async fn ask_again(
    work: &mut Work,
    action: ActionId,
    permission: Permission,
    now: OffsetDateTime,
) -> Result<Outcome, Error> {
    stop::hold_one(work).await?;
    let asked = stored(work, action.into()).await?;
    if stop::is_stopped(work, asked.from.team).await? {
        return Err(Error::Stopped);
    }
    let taken_back = sqlx::query(
        "update app.approvals p set taken_back_at = $2 from app.actions a
          where p.action_id = $1 and a.id = $1 and a.state = 'approved' and p.taken_back_at is null
            and (p.valid_until <= $2 or exists (select from app.standing_rules r
                  where r.id = p.standing_rule_id and r.revoked_at is not null))",
    )
    .bind(asked.id)
    .bind(now)
    .execute(work.connection())
    .await?;
    if taken_back.rows_affected() == 0 {
        return Err(Error::NotApproved);
    }
    sqlx::query("update app.actions set state = 'waiting', run_after = null where id = $1")
        .bind(asked.id)
        .execute(work.connection())
        .await?;
    log::write(work, now, Actor::System, "too_late", asked.id, &json!({})).await?;
    if let Some(read) = question::about(work, &asked).await? {
        if read.hash != read.asked_hash {
            give_up(work, action, "changed", now).await?;
            return Ok(Outcome::Refused(action));
        }
        let question = question::again(work, &asked, read, now).await?;
        return Ok(Outcome::Asked(action, question));
    }
    let proposer = Proposer::of(&asked, permission);
    let rules = rules(work, &proposer).await?;
    if settle(work, &proposer, &asked, &rules, now).await? {
        return Ok(Outcome::Approved(action));
    }
    // It never came with a question, so there is none to ask. The agent has to propose it again.
    give_up(work, action, "not_allowed", now).await?;
    Ok(Outcome::Refused(action))
}

/// Ends an action that cannot run any more, and logs why. Whether it has a yes that counts is for the
/// caller to know.
pub(crate) async fn give_up(
    work: &mut Work,
    action: ActionId,
    why: &str,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let id = Uuid::from(action);
    let ended = sqlx::query(
        "update app.actions set state = 'refused'
          where id = $1 and state in ('proposed', 'waiting', 'approved')",
    )
    .bind(id)
    .execute(work.connection())
    .await?;
    if ended.rows_affected() == 1 {
        log::write(
            work,
            now,
            Actor::System,
            "given_up",
            id,
            &json!({ "why": why }),
        )
        .await?;
    }
    Ok(())
}
