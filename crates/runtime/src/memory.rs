//! What agents remember. A memory names its source, its date and who may use it. An agent is given only
//! what applies to it, and neither side of two facts that disagree.
//!
//! Everything works inside a [`Work`], so that it is saved together with what the caller does.

use growthos_domain::{AgentId, BusinessId, MemoryId};
use growthos_store::{Error, Work};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::records::{optional_id, read, unknown};

/// So long a deleted memory can come back (R-08).
const UNDO: Duration = Duration::days(7);

/// What kind of thing it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// What the owner said about themselves.
    You,
    Fact,
    Event,
    Method,
    Lesson,
}

impl Kind {
    pub const ALL: [Self; 5] = [
        Self::You,
        Self::Fact,
        Self::Event,
        Self::Method,
        Self::Lesson,
    ];

    const fn stored(self) -> &'static str {
        match self {
            Self::You => "you",
            Self::Fact => "fact",
            Self::Event => "event",
            Self::Method => "method",
            Self::Lesson => "lesson",
        }
    }
}

/// Who may use it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Agent(AgentId),
    /// Everyone in this business.
    Business(BusinessId),
    /// Everyone with this role, in whichever business.
    Role(String),
    All,
}

/// On which side something was said. There is no private side yet. Whoever builds it says so here, and
/// nothing of it is stored (R-14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Work,
    Private,
}

/// Where a memory comes from.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    /// In words, as the owner reads it.
    pub label: &'a str,
    pub url: Option<&'a str>,
    /// When it was said or seen.
    pub date: OffsetDateTime,
}

/// Something to remember.
#[derive(Clone, Copy, Debug)]
pub struct NewMemory<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub source: Source<'a>,
    /// The agent that writes it. Nothing for the owner.
    pub by: Option<AgentId>,
    pub scope: &'a Scope,
    pub side: Side,
}

/// Something that is remembered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Memory {
    pub id: MemoryId,
    pub kind: Kind,
    pub text: String,
    pub source_label: String,
    pub source_url: Option<String>,
    pub source_date: OffsetDateTime,
    /// Nothing for the owner.
    pub by: Option<AgentId>,
    pub scope: Scope,
}

/// What a memory said before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Earlier {
    pub text: String,
    /// When these words were replaced.
    pub changed_at: OffsetDateTime,
    /// Nothing for the owner.
    pub changed_by: Option<AgentId>,
}

/// What came of bringing one back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    Back,
    /// The seven days are over.
    TooLate,
    /// It is there, or there never was one.
    NotDeleted,
}

const COLUMNS: &str = "m.id, m.kind, m.text, m.source_label, m.source_url, m.source_date,
        m.by_agent_id, m.scope, m.agent_id, m.business_id, m.role";

/// The pairs that disagree, as `apart`. The few that name another one come first: the database does not know
/// how few, and would compare every memory with every other.
const APART: &str = "with names as materialized (
           select id as one, unnest(disagrees_with) as other from app.memory
            where deleted_at is null and disagrees_with <> '{}'),
         apart as materialized (
           select n.one, n.other from names n join app.memory o on o.id = n.other
            where o.deleted_at is null)";

fn read_memory(row: &PgRow) -> Result<Memory, Error> {
    let scope = match row.try_get("scope")? {
        "agent" => Scope::Agent(row.try_get::<Uuid, _>("agent_id")?.into()),
        "business" => Scope::Business(row.try_get::<Uuid, _>("business_id")?.into()),
        "role" => Scope::Role(row.try_get("role")?),
        "all" => Scope::All,
        _ => return Err(unknown("scope")),
    };
    Ok(Memory {
        id: row.try_get::<Uuid, _>("id")?.into(),
        kind: read(row, "kind", Kind::ALL, Kind::stored)?,
        text: row.try_get("text")?,
        source_label: row.try_get("source_label")?,
        source_url: row.try_get("source_url")?,
        source_date: row.try_get("source_date")?,
        by: optional_id(row, "by_agent_id")?,
        scope,
    })
}

/// A role with one space between its words, however it was written.
fn plain(role: &str) -> String {
    role.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Remembers something. Nothing comes back when it is from the private side, because then nothing is
/// stored (R-14).
///
/// # Errors
///
/// Returns an error if the database refuses, for example because the words or the source say nothing.
pub async fn remember(work: &mut Work, new: NewMemory<'_>) -> Result<Option<MemoryId>, Error> {
    match new.side {
        Side::Private => return Ok(None),
        Side::Work => {}
    }
    let (scope, agent, business, role) = match new.scope {
        Scope::Agent(id) => ("agent", Some(Uuid::from(*id)), None, None),
        Scope::Business(id) => ("business", None, Some(Uuid::from(*id)), None),
        Scope::Role(role) => ("role", None, None, Some(plain(role))),
        Scope::All => ("all", None, None, None),
    };
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.memory (id, kind, text, source_label, source_url, source_date, by_agent_id,
                scope, agent_id, business_id, role)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
    )
    .bind(id)
    .bind(new.kind.stored())
    .bind(new.text)
    .bind(new.source.label)
    .bind(new.source.url)
    .bind(new.source.date)
    .bind(new.by.map(Uuid::from))
    .bind(scope)
    .bind(agent)
    .bind(business)
    .bind(role)
    .execute(work.connection())
    .await?;
    Ok(Some(id.into()))
}

/// Everything that is remembered, the newest first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn all(work: &mut Work) -> Result<Vec<Memory>, Error> {
    let rows = sqlx::query(AssertSqlSafe(format!(
        "select {COLUMNS} from app.memory m where m.deleted_at is null
          order by m.source_date desc, m.id desc"
    )))
    .fetch_all(work.connection())
    .await?;
    rows.iter().map(read_memory).collect()
}

/// What was deleted and can still come back at `now`, with until when. What was deleted last comes first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn deleted(
    work: &mut Work,
    now: OffsetDateTime,
) -> Result<Vec<(Memory, OffsetDateTime)>, Error> {
    let rows = sqlx::query(AssertSqlSafe(format!(
        "select {COLUMNS}, m.undo_until from app.memory m where m.undo_until > $1
          order by m.deleted_at desc, m.id desc"
    )))
    .bind(now)
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| Ok((read_memory(row)?, row.try_get("undo_until")?)))
        .collect()
}

/// Whether there is or was such a memory.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn exists(work: &mut Work, id: MemoryId) -> Result<bool, Error> {
    Ok(
        sqlx::query_scalar("select exists (select from app.memory where id = $1)")
            .bind(Uuid::from(id))
            .fetch_one(work.connection())
            .await?,
    )
}

/// What an agent may use: what is for it, for its business, for its role or for all. Neither side of two
/// facts that disagree is among it. The newest comes first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn for_agent(work: &mut Work, agent: AgentId) -> Result<Vec<Memory>, Error> {
    let rows = sqlx::query(AssertSqlSafe(format!(
        "{APART}
         select {COLUMNS}
           from app.agents a
           join app.teams t on t.id = a.team_id
           join app.memory m on m.scope = 'all' or m.agent_id = a.id
                or m.business_id = t.business_id or lower(m.role) = lower(btrim(regexp_replace(a.role, '\\s+', ' ', 'g')))
          where a.id = $1 and m.deleted_at is null
            and m.id not in (select unnest(array[p.one, p.other]) from apart p)
          order by m.source_date desc, m.id desc"
    )))
    .bind(Uuid::from(agent))
    .fetch_all(work.connection())
    .await?;
    rows.iter().map(read_memory).collect()
}

/// What a memory said before, the last wording first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn history(work: &mut Work, id: MemoryId) -> Result<Vec<Earlier>, Error> {
    let rows = sqlx::query(
        "select text, changed_at, changed_by from app.memory_history
          where memory_id = $1 order by changed_at desc, id desc",
    )
    .bind(Uuid::from(id))
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            Ok(Earlier {
                text: row.try_get("text")?,
                changed_at: row.try_get("changed_at")?,
                changed_by: optional_id(row, "changed_by")?,
            })
        })
        .collect()
}

/// Holds a memory that is there until `work` ends, and gives its words.
async fn hold(work: &mut Work, id: MemoryId) -> Result<Option<String>, Error> {
    Ok(sqlx::query_scalar(
        "select text from app.memory where id = $1 and deleted_at is null for update",
    )
    .bind(Uuid::from(id))
    .fetch_optional(work.connection())
    .await?)
}

/// Gives a memory other words, and keeps the old ones. `by` is nothing for the owner. Says whether there
/// is such a memory.
///
/// # Errors
///
/// Returns an error if the database refuses, for example because the words say nothing.
pub async fn correct(
    work: &mut Work,
    id: MemoryId,
    text: &str,
    by: Option<AgentId>,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    settle(work).await?;
    let Some(before) = hold(work, id).await? else {
        return Ok(false);
    };
    if before == text {
        return Ok(true);
    }
    sqlx::query(
        "insert into app.memory_history (id, memory_id, text, changed_at, changed_by)
         values ($1, $2, $3, $4, $5)",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(id))
    .bind(before)
    .bind(now)
    .bind(by.map(Uuid::from))
    .execute(work.connection())
    .await?;
    sqlx::query("update app.memory set text = $2, changed_at = $3, changed_by = $4 where id = $1")
        .bind(Uuid::from(id))
        .bind(text)
        .bind(now)
        .bind(by.map(Uuid::from))
        .execute(work.connection())
        .await?;
    Ok(true)
}

/// Deletes a memory. No agent uses it from now on, and for seven days it can come back. Says whether it
/// was there.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn delete(work: &mut Work, id: MemoryId, now: OffsetDateTime) -> Result<bool, Error> {
    settle(work).await?;
    let done = sqlx::query(
        "update app.memory set deleted_at = $2, undo_until = $3
          where id = $1 and deleted_at is null",
    )
    .bind(Uuid::from(id))
    .bind(now)
    .bind(now + UNDO)
    .execute(work.connection())
    .await?;
    Ok(done.rows_affected() == 1)
}

/// Brings a deleted memory back, as long as its seven days last (R-08).
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn restore(
    work: &mut Work,
    id: MemoryId,
    now: OffsetDateTime,
) -> Result<Restored, Error> {
    settle(work).await?;
    let until: Option<OffsetDateTime> = sqlx::query_scalar(
        "select undo_until from app.memory where id = $1 and deleted_at is not null for update",
    )
    .bind(Uuid::from(id))
    .fetch_optional(work.connection())
    .await?;
    match until {
        None => return Ok(Restored::NotDeleted),
        Some(until) if until <= now => return Ok(Restored::TooLate),
        Some(_) => {}
    }
    sqlx::query("update app.memory set deleted_at = null, undo_until = null where id = $1")
        .bind(Uuid::from(id))
        .execute(work.connection())
        .await?;
    Ok(Restored::Back)
}

/// Lets one at a time change what is remembered, until `work` ends. The owner can have two windows open, and
/// what one of them settles touches more than one memory. So whoever changes one takes this first.
async fn settle(work: &mut Work) -> Result<(), Error> {
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended('memory ' || app.current_workspace(), 0))",
    )
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Says that two facts disagree, so that no agent uses either until the owner settles it. Says whether
/// that is so now: not when one of them is not there, or when both are the same.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn disagree(work: &mut Work, one: MemoryId, other: MemoryId) -> Result<bool, Error> {
    settle(work).await?;
    if one == other || hold(work, one).await?.is_none() || hold(work, other).await?.is_none() {
        return Ok(false);
    }
    // Once is enough, whichever of them names the other.
    sqlx::query(
        "update app.memory m set disagrees_with = m.disagrees_with || $2
          where m.id = $1 and not $2 = any (m.disagrees_with)
            and not exists (select from app.memory o
                             where o.id = $2 and $1 = any (o.disagrees_with))",
    )
    .bind(Uuid::from(one))
    .bind(Uuid::from(other))
    .execute(work.connection())
    .await?;
    Ok(true)
}

/// The facts that disagree, in pairs, each with the older one first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn conflicts(work: &mut Work) -> Result<Vec<(Memory, Memory)>, Error> {
    let pairs: Vec<(Uuid, Uuid)> = sqlx::query_as(AssertSqlSafe(format!(
        "{APART} select least(one, other), greatest(one, other) from apart order by 1, 2"
    )))
    .fetch_all(work.connection())
    .await?;
    let all = all(work).await?;
    let find = |id: Uuid| all.iter().find(|one| Uuid::from(one.id) == id).cloned();
    Ok(pairs
        .into_iter()
        .filter_map(|(one, other)| find(one).zip(find(other)))
        .collect())
}

/// Whether the two disagree and are both there.
async fn is_open(work: &mut Work, one: MemoryId, other: MemoryId) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(AssertSqlSafe(format!(
        "{APART} select exists (select from apart
                                 where (one = $1 and other = $2) or (one = $2 and other = $1))"
    )))
    .bind(Uuid::from(one))
    .bind(Uuid::from(other))
    .fetch_one(work.connection())
    .await?)
}

/// The owner says that this one of two that disagree is right. The other one is deleted, and can come back
/// for seven days. Then they disagree again. Says no when they do not disagree any more, or one is gone.
/// Then nothing is changed, because the owner looked at something else.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn is_right(
    work: &mut Work,
    id: MemoryId,
    other: MemoryId,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    settle(work).await?;
    Ok(is_open(work, id, other).await? && delete(work, other, now).await?)
}

/// The owner says that both are right, for example after correcting them. Says no when they do not disagree
/// any more, or one is gone. Then nothing is changed.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn both_are_right(
    work: &mut Work,
    one: MemoryId,
    other: MemoryId,
) -> Result<bool, Error> {
    settle(work).await?;
    if !is_open(work, one, other).await? {
        return Ok(false);
    }
    sqlx::query(
        "update app.memory set disagrees_with = array_remove(array_remove(disagrees_with, $1), $2)
          where id in ($1, $2)",
    )
    .bind(Uuid::from(one))
    .bind(Uuid::from(other))
    .execute(work.connection())
    .await?;
    Ok(true)
}
