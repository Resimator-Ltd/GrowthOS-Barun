//! Taking an answer back.

use growthos_domain::{ActionId, MemberId, QuestionId};
use growthos_store::events::{self, Event};
use growthos_store::{Work, jobs};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::{Stored, hash, stored};
use crate::log::{self, Actor};
use crate::propose::{UNDO, Yes, approve};
use crate::{DEADLINE, Error, question, stop};

/// What taking an answer back did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// Nothing of it is there.
    Before,
    /// It had been done, by this yes or by one before it. This action takes it back.
    Reversing(ActionId),
    /// The answer is taken back. What was done by a yes before it is still there, because taking
    /// that back did not work.
    StillThere,
    /// The answer stands, because what it did cannot be taken back now. Only a rule that was made
    /// with it has ended.
    Stands(Stands),
}

/// Why an answer stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// It runs at this moment. When it is done it can be undone.
    Running,
    /// It was started, and nobody knows whether it was done.
    Unsure,
    /// It was done, and it is not something that can be taken back.
    CannotReverse,
}

/// Takes the owner's answer back, within 10 minutes (R-08). The question is open again. What was
/// done already is reversed, once: this is the owner's yes to that reversal and to nothing else
/// (F12).
///
/// A rule that was made with the answer ends in every case, also when what was done cannot be taken
/// back. So the caller always saves `work`, and tells the owner what [`Undone`] says.
///
/// # Errors
///
/// The question is unknown or was asked again since, it has no answer, or the 10 minutes are over. Then nothing has changed.
pub async fn undo(
    work: &mut Work,
    question: QuestionId,
    member: MemberId,
    now: OffsetDateTime,
) -> Result<Undone, Error> {
    stop::hold_one(work).await?;
    let action = question::action_of(work, question).await?;
    let asked = stored(work, action).await?;
    let read = question::about(work, &asked).await?.ok_or(Error::Unknown)?;
    if read.id() != Uuid::from(question) {
        return Err(Error::Unknown);
    }
    if read.state != "answered" {
        return Err(Error::NotAnswered);
    }
    if read.answered_at.is_none_or(|at| at + UNDO <= now) {
        return Err(Error::UndoOver);
    }
    let rule = sqlx::query(
        "update app.standing_rules set revoked_at = $2
          where made_from_question_id = $1 and revoked_at is null",
    )
    .bind(Uuid::from(question))
    .bind(now)
    .execute(work.connection())
    .await?;
    let owner = Actor::Owner(member.into());
    if rule.rows_affected() > 0 {
        log::write(work, now, owner, "rule_ended", action, &json!({})).await?;
    }
    let state: String = sqlx::query_scalar("select state from app.actions where id = $1")
        .bind(action)
        .fetch_one(work.connection())
        .await?;
    match state.as_str() {
        "running" => return Ok(Undone::Stands(Stands::Running)),
        "lost" => return Ok(Undone::Stands(Stands::Unsure)),
        "done" if !asked.facts.reversible => {
            return Ok(Undone::Stands(Stands::CannotReverse));
        }
        _ => {}
    }
    // Of an earlier undo. It may still have to run, or it did not work.
    let earlier: Option<(Uuid, String)> = sqlx::query_as(
        "select id, state from app.actions where reverses_action_id = $1 and state <> 'done'",
    )
    .bind(action)
    .fetch_optional(work.connection())
    .await?;
    let approval: Option<Uuid> = sqlx::query_scalar(
        "update app.approvals set taken_back_at = $2
          where action_id = $1 and taken_back_at is null returning id",
    )
    .bind(action)
    .bind(now)
    .fetch_optional(work.connection())
    .await?;
    sqlx::query(
        "update app.questions set state = 'open', answer = null, answered_at = null,
                answered_by = null, undone_at = $2, undone_by = $3 where id = $1",
    )
    .bind(Uuid::from(question))
    .bind(now)
    .bind(Uuid::from(member))
    .execute(work.connection())
    .await?;
    sqlx::query(
        "update app.actions set state = 'waiting', run_after = null, refused_by_stop = null
          where id = $1",
    )
    .bind(action)
    .execute(work.connection())
    .await?;
    sqlx::query("update app.actions set state = 'proposed' where id = $1")
        .bind(read.no_answer_action())
        .execute(work.connection())
        .await?;
    // It is open again, so its deadline counts again, also one that has passed since the answer.
    if let Some(at) = read.expires_at {
        let key = format!(
            "deadline {} {}",
            Uuid::from(question),
            now.unix_timestamp_nanos()
        );
        jobs::add(work, DEADLINE, &key, question.into(), at).await?;
    }
    log::write(work, now, owner, "undone", action, &json!({})).await?;
    events::tell(work, Event::QuestionCreated(question)).await?;
    match approval {
        Some(approval) if state == "done" => {
            let reversal = reverse(work, asked, approval, member, now).await?;
            Ok(Undone::Reversing(reversal))
        }
        _ => Ok(match earlier {
            None => Undone::Before,
            Some((id, state)) if matches!(state.as_str(), "approved" | "running") => {
                Undone::Reversing(id.into())
            }
            Some(_) => Undone::StillThere,
        }),
    }
}

/// Stores the action that takes `done` back, approved by the owner.
async fn reverse(
    work: &mut Work,
    done: Stored,
    approval: Uuid,
    member: MemberId,
    now: OffsetDateTime,
) -> Result<ActionId, Error> {
    let of = done.id;
    let mut reversal = done;
    reversal.id = Uuid::now_v7();
    // It costs nothing more, and it is not taken back itself.
    reversal.facts.cost_cents = 0;
    reversal.facts.reversible = false;
    let key = format!("undo {approval}");
    if !reversal
        .insert(work, &key, "waiting", Some((of, approval)))
        .await?
    {
        return Err(Error::KeyReused);
    }
    let shown = hash(&(&reversal, of))?;
    approve(work, &reversal, Yes::Undo(member), &shown, None, now).await?;
    Ok(reversal.action())
}
