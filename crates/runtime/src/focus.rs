//! What the owner wants a business to put first. Whoever works for it reads that with the next step.
//!
//! Everything works inside a [`Work`], so that it is saved together with what the caller does.

use growthos_domain::{BusinessId, FocusId};
use growthos_store::{Error, Work};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// How long the owner can take it back, as an answer (R-08).
pub const UNDO: Duration = Duration::minutes(10);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Focus {
    pub id: FocusId,
    pub text: String,
    pub set_at: OffsetDateTime,
}

/// What became of taking it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Undone {
    /// The one before counts again, when there was one.
    Back,
    /// Another one counts, or none.
    Changed,
    TooLate,
}

/// The focus that counts now.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn current(work: &mut Work, business: BusinessId) -> Result<Option<Focus>, Error> {
    let row: Option<(Uuid, String, OffsetDateTime)> = sqlx::query_as(
        "select id, text, set_at from app.focuses
          where business_id = $1 and undone_at is null order by id desc limit 1",
    )
    .bind(Uuid::from(business))
    .fetch_optional(work.connection())
    .await?;
    Ok(row.map(|(id, text, set_at)| Focus {
        id: id.into(),
        text,
        set_at,
    }))
}

/// Sets a focus in the place of the one before. The same words again change nothing, so gives nothing then.
///
/// # Errors
///
/// Returns an error if there is no such business, or if the database refuses the words.
pub async fn set(
    work: &mut Work,
    business: BusinessId,
    text: &str,
    now: OffsetDateTime,
) -> Result<Option<FocusId>, Error> {
    one_at_a_time(work, business).await?;
    if current(work, business)
        .await?
        .is_some_and(|before| before.text == text)
    {
        return Ok(None);
    }
    let id = Uuid::now_v7();
    sqlx::query("insert into app.focuses (id, business_id, text, set_at) values ($1, $2, $3, $4)")
        .bind(id)
        .bind(Uuid::from(business))
        .bind(text)
        .bind(now)
        .execute(work.connection())
        .await?;
    Ok(Some(id.into()))
}

/// Takes back the focus that the owner looked at, while it counts and for as long as [`UNDO`].
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn undo(
    work: &mut Work,
    business: BusinessId,
    id: FocusId,
    now: OffsetDateTime,
) -> Result<Undone, Error> {
    one_at_a_time(work, business).await?;
    let Some(focus) = current(work, business).await?.filter(|one| one.id == id) else {
        return Ok(Undone::Changed);
    };
    if now >= focus.set_at + UNDO {
        return Ok(Undone::TooLate);
    }
    // Also when the clock was set back.
    sqlx::query("update app.focuses set undone_at = greatest($2, set_at) where id = $1")
        .bind(Uuid::from(id))
        .bind(now)
        .execute(work.connection())
        .await?;
    Ok(Undone::Back)
}

/// Two windows at once would each take the other for the one before.
async fn one_at_a_time(work: &mut Work, business: BusinessId) -> Result<(), Error> {
    sqlx::query(
        "select pg_advisory_xact_lock(
                  hashtextextended('focus ' || app.current_workspace() || ' ' || $1::text, 0))",
    )
    .bind(Uuid::from(business))
    .execute(work.connection())
    .await?;
    Ok(())
}
