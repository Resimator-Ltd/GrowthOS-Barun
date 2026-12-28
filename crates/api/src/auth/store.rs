//! What signing in keeps in the database.

use growthos_domain::WorkspaceId;
use growthos_store::{Error, Store};
use time::OffsetDateTime;
use uuid::Uuid;

use super::token::Token;
use super::{LINK_LIFE, LINKS_AT_ONCE, Owner, SESSION_LIFE, VISIT_STEP};

/// Makes sure that the owner exists and has this address. When the address changed, every link and
/// session of the old one ends.
pub(crate) async fn know_owner(store: &Store, email: &str) -> Result<(), Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    // Of two programs that start at once on an empty database, the second waits here for the first.
    sqlx::query(
        "insert into app.workspaces (id, name) values ($1, 'Growth OS') on conflict do nothing",
    )
    .bind(Uuid::from(WorkspaceId::FIRST))
    .execute(work.connection())
    .await?;
    let owner: Option<(Uuid, bool)> =
        sqlx::query_as("select id, email = $1::citext from app.members where role = 'owner'")
            .bind(email)
            .fetch_optional(work.connection())
            .await?;
    match owner {
        Some((_, true)) => {}
        Some((owner, false)) => {
            // In this order. The new address comes first: a link for the old one that is being made
            // right now holds this up, and a later one finds nobody. Then the links: one that is
            // being used holds this up too, and the session it starts is there to be ended.
            for change in [
                "update app.members set email = $2::citext where id = $1",
                "delete from app.sign_in_links where member_id = $1 and $2::text is not null",
                "delete from app.sessions where member_id = $1 and $2::text is not null",
            ] {
                sqlx::query(change)
                    .bind(owner)
                    .bind(email)
                    .execute(work.connection())
                    .await?;
            }
        }
        None => {
            sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
                .bind(Uuid::now_v7())
                .bind(email)
                .execute(work.connection())
                .await?;
        }
    }
    work.commit().await
}

/// Adds a link for the member with this address, and gives the address as we know it. Gives nothing
/// if there is no such member, or if they have enough links.
pub(super) async fn add_link(
    store: &Store,
    email: &str,
    token: &Token,
    now: OffsetDateTime,
) -> Result<Option<String>, Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    // The member first and then the links, as everywhere here. In another order two could each wait
    // for the other.
    let member: Option<(Uuid, String)> = sqlx::query_as(
        "select id, email::text from app.members where email = $1::citext for share",
    )
    .bind(email)
    .fetch_optional(work.connection())
    .await?;
    let Some((member, address)) = member else {
        return Ok(None);
    };
    sqlx::query("delete from app.sign_in_links where expires_at <= $1")
        .bind(now)
        .execute(work.connection())
        .await?;
    let added = sqlx::query(
        "insert into app.sign_in_links (id, member_id, token_hash, expires_at)
         select $1, $2, $3, $4
          where (select count(*) from app.sign_in_links where member_id = $2) < $5",
    )
    .bind(Uuid::now_v7())
    .bind(member)
    .bind(token.hash())
    .bind(now + LINK_LIFE)
    .bind(LINKS_AT_ONCE)
    .execute(work.connection())
    .await?;
    work.commit().await?;
    Ok((added.rows_affected() == 1).then_some(address))
}

/// Takes back a link that was never sent.
pub(super) async fn forget_link(store: &Store, token: &Token) -> Result<(), Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    sqlx::query("delete from app.sign_in_links where token_hash = $1")
        .bind(token.hash())
        .execute(work.connection())
        .await?;
    work.commit().await
}

/// Uses up a link and starts a session for its member. The session that this browser had `before`
/// ends. Says whether the link still worked.
pub(super) async fn use_link(
    store: &Store,
    link: &Token,
    session: &Token,
    before: Option<&Token>,
    browser: Option<&str>,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    // The member first, as a change of the address does it. In another order the two could each wait
    // for the other.
    sqlx::query(
        "select from app.members
          where id = (select member_id from app.sign_in_links where token_hash = $1) for share",
    )
    .bind(link.hash())
    .execute(work.connection())
    .await?;
    // Finding the link and using it are one step, so of two at the same time only one succeeds.
    let member: Option<Uuid> = sqlx::query_scalar(
        "update app.sign_in_links set used_at = $2
          where token_hash = $1 and used_at is null and expires_at > $2
        returning member_id",
    )
    .bind(link.hash())
    .bind(now)
    .fetch_optional(work.connection())
    .await?;
    let Some(member) = member else {
        return Ok(false);
    };
    sqlx::query("delete from app.sessions where expires_at <= $1 or token_hash = $2")
        .bind(now)
        .bind(before.map(Token::hash))
        .execute(work.connection())
        .await?;
    sqlx::query(
        "insert into app.sessions (id, member_id, token_hash, expires_at, last_seen_at, user_agent)
         values ($1, $2, $3, $4, $5, left($6, 300))",
    )
    .bind(Uuid::now_v7())
    .bind(member)
    .bind(session.hash())
    .bind(now + SESSION_LIFE)
    .bind(now)
    .bind(browser)
    .execute(work.connection())
    .await?;
    work.commit().await?;
    Ok(true)
}

pub(super) struct Visit {
    pub(super) owner: Owner,
    /// The session now lasts longer, and the browser should know.
    pub(super) extended: bool,
}

/// Finds the session, and makes it last longer when the last visit is a while ago.
pub(super) async fn visit(
    store: &Store,
    session: &Token,
    now: OffsetDateTime,
) -> Result<Option<Visit>, Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    let found: Option<(Uuid, Uuid, OffsetDateTime)> = sqlx::query_as(
        "select s.id, s.member_id, s.last_seen_at
           from app.sessions s join app.members m on m.id = s.member_id
          where s.token_hash = $1 and s.expires_at > $2 and m.role = 'owner'",
    )
    .bind(session.hash())
    .bind(now)
    .fetch_optional(work.connection())
    .await?;
    let Some((session, member, last_seen)) = found else {
        return Ok(None);
    };
    let extended = now - last_seen >= VISIT_STEP;
    if extended {
        sqlx::query("update app.sessions set last_seen_at = $2, expires_at = $3 where id = $1")
            .bind(session)
            .bind(now)
            .bind(now + SESSION_LIFE)
            .execute(work.connection())
            .await?;
    }
    work.commit().await?;
    Ok(Some(Visit {
        owner: Owner { member, session },
        extended,
    }))
}

/// Whether this session has not ended.
pub(super) async fn lasts(
    store: &Store,
    session: Uuid,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    Ok(sqlx::query_scalar(
        "select exists (select from app.sessions where id = $1 and expires_at > $2)",
    )
    .bind(session)
    .bind(now)
    .fetch_one(work.connection())
    .await?)
}

pub(super) async fn end_session(store: &Store, session: Uuid) -> Result<(), Error> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    sqlx::query("delete from app.sessions where id = $1")
        .bind(session)
        .execute(work.connection())
        .await?;
    work.commit().await
}
