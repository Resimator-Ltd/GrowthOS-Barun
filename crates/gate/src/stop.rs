//! The emergency stop (R-09, F15).

use growthos_domain::{AgentId, MemberId, TeamId};
use growthos_store::Work;
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::stored;
use crate::log::{self, Actor};
use crate::{Error, question};

/// A stop that the owner pressed. It counts for every team that was not started again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub at: OffsetDateTime,
    pub started: Vec<TeamId>,
}

impl Stop {
    /// Whether this team still stands still.
    #[must_use]
    pub fn holds(&self, team: TeamId) -> bool {
        !self.started.contains(&team)
    }
}

/// The last stop, if there ever was one.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn last_stop(work: &mut Work) -> Result<Option<Stop>, Error> {
    let stop: Option<(OffsetDateTime, Vec<Uuid>)> =
        sqlx::query_as("select stopped_at, started_teams from app.stops order by id desc limit 1")
            .fetch_optional(work.connection())
            .await?;
    Ok(stop.map(|(at, started)| Stop {
        at,
        started: started.into_iter().map(TeamId::from).collect(),
    }))
}

/// The agents that something runs for at this moment. After a stop they finish that and nothing
/// more.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn busy(work: &mut Work) -> Result<Vec<AgentId>, Error> {
    let busy: Vec<Uuid> =
        sqlx::query_scalar("select distinct agent_id from app.actions where state = 'running'")
            .fetch_all(work.connection())
            .await?;
    Ok(busy.into_iter().map(AgentId::from).collect())
}

/// Stops every agent. When `work` is saved, nothing starts any more. The caller saves it at once
/// and then calls [`refuse_approved`].
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn stop_all(work: &mut Work, member: MemberId, now: OffsetDateTime) -> Result<(), Error> {
    // It takes no lock and waits for nobody. Pressing twice is one stop.
    let stopped = sqlx::query(
        "insert into app.stops (id, stopped_at, stopped_by)
         select $1, $2, $3
          where not coalesce((select started_teams = '{}' from app.stops order by id desc limit 1),
                             false)",
    )
    .bind(Uuid::now_v7())
    .bind(now)
    .bind(Uuid::from(member))
    .execute(work.connection())
    .await?;
    if stopped.rows_affected() == 1 {
        let owner = Actor::Owner(member.into());
        log::write(work, now, owner, "stopped_all", None, &json!({})).await?;
    }
    Ok(())
}

/// Refuses what was approved before a stop and has not started. It waits until whatever is just
/// being started has started, so afterwards nothing can start any more by an older look at the
/// table. If this fails the stop holds all the same.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn refuse_approved(work: &mut Work, now: OffsetDateTime) -> Result<(), Error> {
    hold_all(work).await?;
    refuse(work, now).await
}

async fn refuse(work: &mut Work, now: OffsetDateTime) -> Result<(), Error> {
    // An undo is not refused. It waits for its team.
    let refused: Vec<Uuid> = sqlx::query_scalar(
        "update app.actions a set state = 'refused', refused_by_stop = s.id
           from (select id, started_teams from app.stops order by id desc limit 1) s
          where a.state = 'approved' and a.reverses_action_id is null
            and a.team_id <> all (s.started_teams)
         returning a.id",
    )
    .fetch_all(work.connection())
    .await?;
    sqlx::query(
        "update app.approvals set taken_back_at = $2
          where action_id = any($1) and taken_back_at is null",
    )
    .bind(&refused)
    .bind(now)
    .execute(work.connection())
    .await?;
    for action in refused {
        log::write(work, now, Actor::System, "stopped", action, &json!({})).await?;
    }
    Ok(())
}

/// Starts one team again, and no other. What the owner had approved for it before the stop, and had
/// not run, is asked again. What an agent had wanted to do alone is not: nothing starts by itself.
///
/// The caller makes sure that there is such a team.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn start_team(
    work: &mut Work,
    team: TeamId,
    member: MemberId,
    now: OffsetDateTime,
) -> Result<(), Error> {
    hold_all(work).await?;
    let id = Uuid::from(team);
    if !is_stopped(work, id).await? {
        return Ok(());
    }
    // Usually this was done at the stop.
    refuse(work, now).await?;
    sqlx::query(
        "update app.stops set started_teams = array_append(started_teams, $1)
          where id = (select id from app.stops order by id desc limit 1)",
    )
    .bind(id)
    .execute(work.connection())
    .await?;
    let owner = Actor::Owner(member.into());
    log::write(
        work,
        now,
        owner,
        "started_team",
        None,
        &json!({ "team": id }),
    )
    .await?;
    let refused: Vec<Uuid> = sqlx::query_scalar(
        "select id from app.actions where team_id = $1 and refused_by_stop is not null order by id",
    )
    .bind(id)
    .fetch_all(work.connection())
    .await?;
    for action in refused {
        let asked = stored(work, action).await?;
        let read = question::about(work, &asked).await?;
        let read = read.filter(|read| read.hash == read.asked_hash);
        let state = if read.is_some() { "waiting" } else { "refused" };
        sqlx::query(
            "update app.actions set state = $2, run_after = null, refused_by_stop = null
              where id = $1",
        )
        .bind(action)
        .bind(state)
        .execute(work.connection())
        .await?;
        if let Some(read) = read {
            question::again(work, &asked, read, now).await?;
        }
    }
    Ok(())
}

pub(crate) async fn is_stopped(work: &mut Work, team: Uuid) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(
        "select coalesce((select $1 <> all (started_teams)
                            from app.stops order by id desc limit 1), false)",
    )
    .bind(team)
    .fetch_one(work.connection())
    .await?)
}

/// Taken first by everything here that decides, approves or starts, before it holds any row. A stop
/// waits for the ones that have it, and the ones that come later wait for the stop.
pub(crate) async fn hold_one(work: &mut Work) -> Result<(), Error> {
    sqlx::query(
        "select pg_advisory_xact_lock_shared(
                  hashtextextended('stop ' || app.current_workspace(), 0))",
    )
    .execute(work.connection())
    .await?;
    Ok(())
}

async fn hold_all(work: &mut Work) -> Result<(), Error> {
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended('stop ' || app.current_workspace(), 0))",
    )
    .execute(work.connection())
    .await?;
    Ok(())
}
