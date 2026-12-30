//! The emergency stop, and starting one team at a time (R-09).

use std::sync::Arc;
use std::time::Duration;

use axum::{Extension, Json};
use growthos_domain::{AgentId, BusinessId, Clock, TeamId, WorkspaceId};
use growthos_gate as gate;
use growthos_runtime::records::{self, Agent};
use growthos_runtime::tasks;
use growthos_store::{Store, Work};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, UtcOffset};
use tokio::sync::Notify;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::problem::Problem;

/// How far the stop is.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StopState {
    /// How many agents stand still because of the stop. An agent that still finishes something is
    /// not counted, and none is until the server is sure of it.
    stopped: usize,
    /// How many agents there are.
    of: usize,
    /// When the owner pressed it. Nothing when every team works again.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    stopped_at: Option<OffsetDateTime>,
    teams: Vec<TeamState>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct TeamState {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    /// How many agents it has.
    agents: usize,
    stopped: bool,
}

/// The stop that lasts, and who still does something. Every page that says who stands still asks this.
pub(crate) struct Standing {
    stop: Option<gate::Stop>,
    /// By themselves, or with their business.
    paused: Vec<AgentId>,
    paused_businesses: Vec<BusinessId>,
    busy: Vec<AgentId>,
}

impl Standing {
    pub(crate) async fn read(work: &mut Work) -> Result<Self, Problem> {
        // The stop first. Once it is settled, whatever still started before it is seen as busy.
        let stop = gate::last_stop(work).await?;
        let paused = records::paused(work).await?;
        let paused_businesses = records::paused_businesses(work).await?;
        let mut busy = gate::busy(work).await?;
        busy.extend(tasks::busy(work).await?);
        Ok(Self {
            stop,
            paused,
            paused_businesses,
            busy,
        })
    }

    pub(crate) fn holds(&self, team: TeamId) -> bool {
        self.stop.as_ref().is_some_and(|stop| stop.holds(team))
    }

    /// By itself, or with its business.
    pub(crate) fn is_paused(&self, agent: &Agent) -> bool {
        self.paused.contains(&agent.id)
    }

    /// Whether the stop holds it for certain. One that finishes a step is not stopped yet.
    fn is_stopped(&self, agent: &Agent) -> bool {
        self.stop.as_ref().is_some_and(|stop| stop.settled)
            && self.holds(agent.team)
            && !self.busy.contains(&agent.id)
    }

    /// Whether nobody goes on with a task that `next` would go on with: that agent stands still, or the business
    /// that it is for. Whoever is at a step of it still finishes that.
    pub(crate) fn task_stands_still(
        &self,
        next: &Agent,
        business: Option<BusinessId>,
        is_at_work: bool,
    ) -> bool {
        let is_paused = |id| self.paused_businesses.contains(&id);
        !is_at_work
            && (self.is_paused(next) || self.holds(next.team) || business.is_some_and(is_paused))
    }

    /// Whether it is stopped or paused, and does nothing any more.
    pub(crate) fn stands_still(&self, agent: &Agent) -> bool {
        self.is_stopped(agent)
            || (self.paused.contains(&agent.id) && !self.busy.contains(&agent.id))
    }
}

async fn state(work: &mut Work) -> Result<StopState, Problem> {
    let standing = Standing::read(work).await?;
    let agents = records::agents(work).await?;
    let teams: Vec<_> = records::teams(work)
        .await?
        .into_iter()
        .map(|team| TeamState {
            id: team.id.into(),
            name: team.name,
            agents: agents.iter().filter(|agent| agent.team == team.id).count(),
            stopped: standing.holds(team.id),
        })
        .collect();
    Ok(StopState {
        stopped: agents
            .iter()
            .filter(|agent| standing.is_stopped(agent))
            .count(),
        of: agents.len(),
        stopped_at: standing.stop.as_ref().map(|stop| stop.at),
        teams,
    })
}

/// How far the stop is.
#[utoipa::path(get, path = "/stop-all", responses((status = 200, body = StopState)))]
pub(crate) async fn stop_state(
    Extension(shared): Extension<Shared>,
) -> Result<Json<StopState>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
}

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct StopAll {
    /// Must be true, so that no stray request stops everything.
    confirm: bool,
}

/// Stops every agent in every business. From this moment the server refuses everything that they
/// want to do.
#[utoipa::path(post, path = "/stop-all", request_body = StopAll, responses((status = 200, body = StopState)))]
pub(crate) async fn stop_all(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Body(ask): Body<StopAll>,
) -> Result<Json<StopState>, Problem> {
    if !ask.confirm {
        return Err(Problem::unreadable());
    }
    // In a task of its own: it goes on when the page is closed at this moment.
    let stopping = tokio::spawn(stop(shared.clone(), owner));
    stopping.await.map_err(|_| Problem::server_error())??;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
}

/// How often it tries to refuse what was approved, before the owner gets an answer.
const TRIES: u8 = 3;
/// How long it waits between the tries after that: twice as long each time, up to the longest.
const PAUSE: Duration = Duration::from_secs(1);
const LONGEST_PAUSE: Duration = Duration::from_secs(30);

/// Stops everything, and refuses what was approved. When that does not work now, it goes on in the
/// background.
async fn stop(shared: Shared, owner: Owner) -> Result<(), Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    gate::stop_all(&mut work, owner.member.into(), now).await?;
    work.commit().await?;
    // From here on the stop holds, whatever happens to the rest. Until the rest is done, no agent is
    // said to stand still.
    for _ in 0..TRIES {
        if refuse(&shared.store, now).await {
            return Ok(());
        }
    }
    shared.unsure.notify_one();
    Ok(())
}

/// Goes on refusing what a stop left approved, for as long as it takes, so that the page does not say
/// "Stopping" for ever. It looks when the program starts, because the one before it may have ended in
/// the middle of a stop, and then whenever `unsure` says so.
pub(crate) async fn settle(store: Store, clock: Arc<dyn Clock>, unsure: Arc<Notify>) {
    loop {
        let mut pause = PAUSE;
        while !settled(&store, clock.now()).await {
            tokio::time::sleep(pause).await;
            pause = (pause * 2).min(LONGEST_PAUSE);
        }
        unsure.notified().await;
    }
}

/// Makes the last stop sure, if there is one that is not. Says whether nothing is left to do.
async fn settled(store: &Store, now: OffsetDateTime) -> bool {
    let unsure = async {
        let mut work = store.begin(WorkspaceId::FIRST).await?;
        let stop = gate::last_stop(&mut work).await?;
        Ok::<_, gate::Error>(stop.is_some_and(|stop| !stop.settled))
    };
    match unsure.await {
        Ok(false) => true,
        Ok(true) => refuse(store, now).await,
        Err(error) => {
            tracing::error!("cannot see whether everything is stopped: {error}");
            false
        }
    }
}

/// Says whether it worked.
async fn refuse(store: &Store, now: OffsetDateTime) -> bool {
    let refused = async {
        let mut work = store.begin(WorkspaceId::FIRST).await?;
        gate::refuse_approved(&mut work, now).await?;
        Ok::<_, gate::Error>(work.commit().await?)
    };
    let refused = refused.await;
    if let Err(error) = &refused {
        tracing::error!("everything is stopped, but the approved actions wait: {error}");
    }
    refused.is_ok()
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StartTeam {
    /// The stop that the owner saw. One that was pressed after it still holds.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    stopped_at: OffsetDateTime,
}

/// Starts one team again after a stop.
#[utoipa::path(post, path = "/teams/{id}/start", params(("id" = String, Path)), request_body = StartTeam, responses((status = 200, body = StopState)))]
pub(crate) async fn start_team(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(start): Body<StartTeam>,
) -> Result<Json<StopState>, Problem> {
    // One at the very end of the calendar has no counterpart in the time of the database.
    let stopped_at = start
        .stopped_at
        .checked_to_offset(UtcOffset::UTC)
        .ok_or_else(Problem::unreadable)?;
    let team = TeamId::from(id);
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let teams = records::teams(&mut work).await?;
    let teams: Vec<_> = teams.iter().map(|team| team.id).collect();
    if !teams.contains(&team) {
        return Err(Problem::not_found());
    }
    gate::start_team(
        &mut work,
        team,
        &teams,
        stopped_at,
        owner.member.into(),
        shared.clock.now(),
    )
    .await?;
    work.commit().await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
}
