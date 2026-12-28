//! The emergency stop, and starting one team at a time (R-09).

use std::time::Duration;

use axum::extract::Path;
use axum::{Extension, Json};
use growthos_domain::{TeamId, WorkspaceId};
use growthos_gate as gate;
use growthos_runtime::records;
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::Body;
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
    #[schema(value_type = Option<String>, format = DateTime)]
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

async fn state(work: &mut Work) -> Result<StopState, Problem> {
    // The stop first. Once it is settled, whatever still started before it is seen as busy.
    let stop = gate::last_stop(work).await?;
    let holds = |team: TeamId| stop.as_ref().is_some_and(|stop| stop.holds(team));
    let busy = gate::busy(work).await?;
    let agents = records::agents(work).await?;
    let teams: Vec<_> = records::teams(work)
        .await?
        .into_iter()
        .map(|team| TeamState {
            id: team.id.into(),
            name: team.name,
            agents: agents.iter().filter(|agent| agent.team == team.id).count(),
            stopped: holds(team.id),
        })
        .collect();
    let settled = stop.as_ref().is_some_and(|stop| stop.settled);
    Ok(StopState {
        stopped: agents
            .iter()
            .filter(|agent| settled && holds(agent.team) && !busy.contains(&agent.id))
            .count(),
        of: agents.len(),
        stopped_at: stop.as_ref().map(|stop| stop.at),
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
    if !stopping.await.map_err(|_| Problem::server_error())?? {
        tokio::spawn(settle(shared.clone()));
    }
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
}

/// How often it tries to refuse what was approved, before the owner gets an answer.
const TRIES: u8 = 3;
/// How often it goes on trying after that, and how long it waits between.
const MORE_TRIES: u8 = 60;
const PAUSE: Duration = Duration::from_secs(1);

/// Stops everything. Says whether what was approved is refused, too.
async fn stop(shared: Shared, owner: Owner) -> Result<bool, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    gate::stop_all(&mut work, owner.member.into(), now).await?;
    work.commit().await?;
    // From here on the stop holds, whatever happens to the rest. Until the rest is done, no agent is
    // said to stand still.
    for _ in 0..TRIES {
        if refuse(&shared, now).await {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Goes on after the owner has an answer, so that the page does not say "Stopping" for ever.
async fn settle(shared: Shared) {
    for _ in 0..MORE_TRIES {
        tokio::time::sleep(PAUSE).await;
        if refuse(&shared, shared.clock.now()).await {
            return;
        }
    }
}

/// Says whether it worked.
async fn refuse(shared: &Shared, now: OffsetDateTime) -> bool {
    let refused = async {
        let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
        gate::refuse_approved(&mut work, now).await?;
        Ok::<_, gate::Error>(work.commit().await?)
    };
    let refused = refused.await;
    if let Err(error) = &refused {
        tracing::error!("everything is stopped, but the approved actions wait: {error}");
    }
    refused.is_ok()
}

/// Starts one team again after a stop.
#[utoipa::path(post, path = "/teams/{id}/start", params(("id" = String, Path)), responses((status = 200, body = StopState)))]
pub(crate) async fn start_team(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Path(id): Path<String>,
) -> Result<Json<StopState>, Problem> {
    let team = Uuid::parse_str(&id).map_err(|_| Problem::not_found())?;
    let team = TeamId::from(team);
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
        owner.member.into(),
        shared.clock.now(),
    )
    .await?;
    work.commit().await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
}
