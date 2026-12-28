//! The job queue: what must happen, and when (D2).

use growthos_domain::WorkspaceId;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::{Error, Store, Work};

/// How long one worker has a job. If it has not finished by then it is taken to be gone, and the
/// job is delivered again. So whatever a job does must have given up long before.
pub const LEASE: Duration = Duration::minutes(10);

/// Something to do, taken by one worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    id: Uuid,
    /// What to do. The module that asked for it knows the word.
    pub kind: String,
    /// What it is about.
    pub subject: Uuid,
    /// How often it was delivered, with this time.
    pub attempts: i32,
}

/// Asks for something at a time. A second time with the same key adds nothing.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn add(
    work: &mut Work,
    kind: &str,
    key: &str,
    subject: Uuid,
    run_at: OffsetDateTime,
) -> Result<(), Error> {
    sqlx::query(
        "insert into app.jobs (id, kind, key, subject_id, run_at) values ($1, $2, $3, $4, $5)
         on conflict (workspace_id, key) do nothing",
    )
    .bind(Uuid::now_v7())
    .bind(kind)
    .bind(key)
    .bind(subject)
    .bind(run_at)
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Takes the job that has waited longest, if one is due. Two workers never get the same one, unless
/// the first does not finish it in time.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn take(
    store: &Store,
    workspace: WorkspaceId,
    now: OffsetDateTime,
) -> Result<Option<Job>, Error> {
    let mut work = store.begin(workspace).await?;
    let job: Option<(Uuid, String, Uuid, i32)> = sqlx::query_as(
        "update app.jobs set leased_until = $2, attempts = attempts + 1
          where id = (select id from app.jobs
                       where done_at is null and run_at <= $1
                         and (leased_until is null or leased_until <= $1)
                       order by run_at, id for update skip locked limit 1)
         returning id, kind, subject_id, attempts",
    )
    .bind(now)
    .bind(now + LEASE)
    .fetch_optional(work.connection())
    .await?;
    work.commit().await?;
    Ok(job.map(|(id, kind, subject, attempts)| Job {
        id,
        kind,
        subject,
        attempts,
    }))
}

/// Says that a job needs nothing more. Saved together with what the job changed.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn finish(work: &mut Work, job: &Job, now: OffsetDateTime) -> Result<(), Error> {
    sqlx::query("update app.jobs set done_at = $2, leased_until = null where id = $1")
        .bind(job.id)
        .bind(now)
        .execute(work.connection())
        .await?;
    Ok(())
}

/// Gives a job back, to be delivered again at `run_at`.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn later(work: &mut Work, job: &Job, run_at: OffsetDateTime) -> Result<(), Error> {
    sqlx::query(
        "update app.jobs set run_at = $2, leased_until = null where id = $1 and done_at is null",
    )
    .bind(job.id)
    .bind(run_at)
    .execute(work.connection())
    .await?;
    Ok(())
}
