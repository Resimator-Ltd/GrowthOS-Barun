//! The emergency stop (R-09, F15).

use growthos_domain::{AgentId, MemberId, TeamId};
use growthos_store::Work;
use growthos_store::events::{self, Event};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::stored;
use crate::later::give_up;
use crate::log::{self, Actor};
use crate::propose::UNDO;
use crate::{Error, question};

/// The stop that the owner pressed last. It counts for every team that was not started again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub at: OffsetDateTime,
    pub started: Vec<TeamId>,
    /// Whether nothing is just being started any more by a look at the table from before the stop.
    /// Until then nobody can say that an agent stands still.
    pub settled: bool,
}

impl Stop {
    /// Whether this team still stands still.
    #[must_use]
    pub fn holds(&self, team: TeamId) -> bool {
        !self.started.contains(&team)
    }
}

/// The stop that lasts, if there is one.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn last_stop(work: &mut Work) -> Result<Option<Stop>, Error> {
    let stop: Option<(OffsetDateTime, Vec<Uuid>, bool, bool)> = sqlx::query_as(
        "select stopped_at, started_teams, settled_at is not null, over
           from app.stops order by number desc limit 1",
    )
    .fetch_optional(work.connection())
    .await?;
    Ok(stop
        .filter(|(.., over)| !over)
        .map(|(at, started, settled, _)| Stop {
            at,
            started: started.into_iter().map(TeamId::from).collect(),
            settled,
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
    // It takes no lock, waits for nobody and looks at nothing. Every press is a stop of its own, so
    // that a start from before it cannot lift it.
    sqlx::query("insert into app.stops (id, stopped_at, stopped_by) values ($1, $2, $3)")
        .bind(Uuid::now_v7())
        .bind(now)
        .bind(Uuid::from(member))
        .execute(work.connection())
        .await?;
    let owner = Actor::Owner(member.into());
    log::write(work, now, owner, "stopped_all", None, &json!({})).await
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
    refuse(work, now).await?;
    sqlx::query(
        "update app.stops set settled_at = $1
          where number = (select max(number) from app.stops) and settled_at is null",
    )
    .bind(now)
    .execute(work.connection())
    .await?;
    // Told here and not in `stop_all`: nothing beside the stop itself may hold it up.
    Ok(events::tell(work, Event::StopChanged).await?)
}

async fn refuse(work: &mut Work, now: OffsetDateTime) -> Result<(), Error> {
    // An undo is not refused. It waits for its team.
    let refused: Vec<Uuid> = sqlx::query_scalar(
        "update app.actions a set state = 'refused', refused_by_stop = s.id
           from (select id, started_teams, over from app.stops order by number desc limit 1) s
          where not s.over and a.state = 'approved' and a.reverses_action_id is null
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

/// Starts one team again, and no other. It lifts the stop of `stopped_at`, which is the one that the
/// owner saw. When another was pressed since, nothing happens.
///
/// Nothing starts by itself. What the owner had approved for the team and had not run is asked
/// again, and so is a question that nobody could say yes to before its deadline. What an agent had
/// wanted to do alone stays refused. Only an undo that waited goes on.
///
/// `teams` are all teams there are, and `team` is one of them. When the last of them starts, the stop
/// is over, so a list that leaves one out ends it too early.
///
/// # Errors
///
/// The database refuses, cannot be reached, or something else holds this up for too long. Then the
/// caller must drop `work`, and the team stands still.
pub async fn start_team(
    work: &mut Work,
    team: TeamId,
    teams: &[TeamId],
    stopped_at: OffsetDateTime,
    member: MemberId,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let id = Uuid::from(team);
    // Before it waits for anything.
    let lifted: Option<i64> = sqlx::query_scalar(
        "select number from app.stops
          where number = (select max(number) from app.stops) and not over
            and $1 <> all (started_teams) and stopped_at = $2",
    )
    .bind(id)
    .bind(stopped_at)
    .fetch_optional(work.connection())
    .await?;
    let Some(lifted) = lifted else {
        return Ok(());
    };
    // Usually this was done at the stop.
    refuse_approved(work, now).await?;
    let teams: Vec<Uuid> = teams.iter().copied().map(Uuid::from).collect();
    let started = sqlx::query(
        "update app.stops
            set started_teams = array_append(started_teams, $2),
                over = array_append(started_teams, $2) @> $3
          where number = $1 and number = (select max(number) from app.stops)
            and $2 <> all (started_teams)",
    )
    .bind(lifted)
    .bind(id)
    .bind(teams)
    .execute(work.connection())
    .await?;
    if started.rows_affected() == 0 {
        // Stopped again meanwhile, or started twice.
        return Ok(());
    }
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
    ask_missed(work, id, now).await?;
    let refused: Vec<Uuid> = sqlx::query_scalar(
        "select id from app.actions where team_id = $1 and refused_by_stop is not null order by id",
    )
    .bind(id)
    .fetch_all(work.connection())
    .await?;
    for action in refused {
        let asked = stored(work, action).await?;
        let read = question::about(work, &asked).await?;
        sqlx::query(
            "update app.actions set state = 'waiting', run_after = null, refused_by_stop = null
              where id = $1",
        )
        .bind(action)
        .execute(work.connection())
        .await?;
        let Some(read) = read.filter(|read| read.hash == read.asked_hash) else {
            give_up(work, action.into(), "stopped", now).await?;
            continue;
        };
        // The answer can no longer be undone, so a rule that could still be undone with it ends too.
        let rule = sqlx::query(
            "update app.standing_rules set revoked_at = $2
              where made_from_question_id = $1 and revoked_at is null and made_at > $3",
        )
        .bind(read.id())
        .bind(now)
        .bind(now - UNDO)
        .execute(work.connection())
        .await?;
        if rule.rows_affected() > 0 {
            log::write(work, now, Actor::System, "rule_ended", action, &json!({})).await?;
        }
        question::again(work, &asked, read, now).await?;
    }
    Ok(())
}

/// Asks the open questions again whose deadline passed, because the owner could not say yes. Also one
/// that passed just before the stop and was not ended yet: a start runs nothing by itself.
async fn ask_missed(work: &mut Work, team: Uuid, now: OffsetDateTime) -> Result<(), Error> {
    let missed: Vec<Uuid> = sqlx::query_scalar(
        "select a.id from app.actions a join app.questions q on q.action_id = a.id
          where a.team_id = $1 and q.state = 'open' and q.replaced_at is null
            and q.expires_at <= $2
          order by a.id",
    )
    .bind(team)
    .bind(now)
    .fetch_all(work.connection())
    .await?;
    for action in missed {
        let asked = stored(work, action).await?;
        // One that was changed is left to its deadline, which refuses it.
        if let Some(read) = question::about(work, &asked).await?
            && read.hash == read.asked_hash
        {
            question::again(work, &asked, read, now).await?;
        }
    }
    Ok(())
}

pub(crate) async fn is_stopped(work: &mut Work, team: Uuid) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(
        "select coalesce((select not over and $1 <> all (started_teams)
                            from app.stops order by number desc limit 1), false)",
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

/// While this waits, everything new waits behind it, so it gives up after a while.
async fn hold_all(work: &mut Work) -> Result<(), Error> {
    sqlx::query("set local lock_timeout = '1s'")
        .execute(work.connection())
        .await?;
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended('stop ' || app.current_workspace(), 0))",
    )
    .execute(work.connection())
    .await?;
    Ok(())
}
