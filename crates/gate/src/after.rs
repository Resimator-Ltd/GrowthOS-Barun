//! What an agent that proposed something may know and do afterwards.

use growthos_domain::{ActionId, QuestionId, TeamId};
use growthos_store::Work;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::propose::UNDO;
use crate::{Error, stop};

/// An undo that was pressed in the last moment may not be saved yet.
const ON_ITS_WAY: Duration = Duration::minutes(1);

/// What became of an action in the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    /// The owner or a rule said no, it was too late, or it did not work. It is certain that nothing
    /// was done.
    NotDone,
    /// No answer came in time, and what the question said would happen then was done.
    Instead,
    /// It was done. The owner did not want it any more, but taking it back did not work. What the
    /// question said would happen with no answer may have been done too.
    StillThere,
    /// Nobody knows whether it was done, or whether it is still there.
    Unsure,
}

/// What became of an action, once that is final. Nothing while it waits for an answer, for its time
/// or for its team, while it runs or is taken back, and while the owner can still undo the answer.
///
/// # Errors
///
/// There is no such action.
pub async fn end_of(
    work: &mut Work,
    action: ActionId,
    now: OffsetDateTime,
) -> Result<Option<End>, Error> {
    let (state, by_stop, undoable, instead, instead_by_stop): (
        String,
        bool,
        bool,
        Option<String>,
        bool,
    ) = sqlx::query_as(
        "select a.state, a.refused_by_stop is not null,
                exists (select from app.questions q
                         where q.action_id = a.id and q.state = 'answered' and q.answered_at > $2),
                n.state, n.refused_by_stop is not null
           from app.actions a
           left join app.questions e on e.action_id = a.id and e.state = 'expired'
                                    and e.replaced_at is null
           left join app.actions n on n.id = e.no_answer_action_id
          where a.id = $1",
    )
    .bind(Uuid::from(action))
    .bind(now - UNDO - ON_ITS_WAY)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    if undoable || by_stop || instead_by_stop {
        return Ok(None);
    }
    match state.as_str() {
        "done" => return Ok(Some(End::Done)),
        "lost" => return Ok(Some(End::Unsure)),
        "refused" | "failed" => {}
        _ => return Ok(None),
    }
    // It may have been done by an earlier yes, which the owner undid.
    let taken_back: Vec<String> = sqlx::query_scalar(
        "select state from app.actions where reverses_action_id = $1 and state <> 'done'",
    )
    .bind(Uuid::from(action))
    .fetch_all(work.connection())
    .await?;
    let over = |state: &String| matches!(state.as_str(), "failed" | "refused" | "lost" | "done");
    if !taken_back.iter().chain(&instead).all(over) {
        return Ok(None);
    }
    let lost = |state: &String| state == "lost";
    Ok(Some(if taken_back.iter().chain(&instead).any(lost) {
        End::Unsure
    } else if !taken_back.is_empty() {
        End::StillThere
    } else if instead.as_deref() == Some("done") {
        End::Instead
    } else {
        End::NotDone
    }))
}

/// Whether the last word about an action was the owner's no, or that no answer came in time. An action that
/// got a yes and was then not done is something else.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn is_refused(work: &mut Work, action: ActionId) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(
        "select exists (select from app.questions
                         where action_id = $1 and replaced_at is null
                           and (state = 'expired' or (state = 'answered' and answer = 'no')))",
    )
    .bind(Uuid::from(action))
    .fetch_one(work.connection())
    .await?)
}

/// Whether an agent of this team may begin something. Called before `work` holds any row, and then a
/// stop waits until `work` ends, so that whatever begins is seen by it.
///
/// # Errors
///
/// [`Error::Stopped`] while the team stands still (R-09).
pub async fn may_begin(work: &mut Work, team: TeamId) -> Result<(), Error> {
    stop::hold_one(work).await?;
    if stop::is_stopped(work, team.into()).await? {
        return Err(Error::Stopped);
    }
    Ok(())
}

/// The question about an action that the owner can answer now. Nothing when there is none, for example
/// because it was answered, its time is over, or a rule let the action through.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn open_question(
    work: &mut Work,
    action: ActionId,
    now: OffsetDateTime,
) -> Result<Option<QuestionId>, Error> {
    let open: Option<(Uuid, Uuid, bool)> = sqlx::query_as(
        "select q.id, a.team_id, coalesce(q.expires_at <= $2, false)
           from app.questions q join app.actions a on a.id = q.action_id
          where q.action_id = $1 and q.state = 'open' and q.replaced_at is null",
    )
    .bind(Uuid::from(action))
    .bind(now)
    .fetch_optional(work.connection())
    .await?;
    let Some((id, team, is_over)) = open else {
        return Ok(None);
    };
    // No question ends while its team is stopped (F15).
    if is_over && !stop::is_stopped(work, team).await? {
        return Ok(None);
    }
    Ok(Some(id.into()))
}

/// The action that was proposed with this key. Nothing when none was.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn proposed_as(work: &mut Work, key: &str) -> Result<Option<ActionId>, Error> {
    let id: Option<Uuid> =
        sqlx::query_scalar("select id from app.actions where idempotency_key = $1")
            .bind(key)
            .fetch_optional(work.connection())
            .await?;
    Ok(id.map(ActionId::from))
}
