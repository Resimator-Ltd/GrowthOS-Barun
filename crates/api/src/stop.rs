//! The emergency stop, and starting one team at a time (R-09).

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
    /// How many agents stand still because of the stop.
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
    stopped: bool,
}

async fn state(work: &mut Work) -> Result<StopState, Problem> {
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
            stopped: holds(team.id),
        })
        .collect();
    let any = teams.is_empty() || teams.iter().any(|team| team.stopped);
    Ok(StopState {
        stopped: agents
            .iter()
            .filter(|agent| holds(agent.team) && !busy.contains(&agent.id))
            .count(),
        of: agents.len(),
        stopped_at: stop.as_ref().filter(|_| any).map(|stop| stop.at),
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
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    gate::stop_all(&mut work, owner.member.into(), now).await?;
    work.commit().await?;
    // From here on the stop holds, whatever happens to the rest.
    let refused = async {
        let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
        gate::refuse_approved(&mut work, now).await?;
        Ok::<_, gate::Error>(work.commit().await?)
    };
    if let Err(error) = refused.await {
        tracing::error!("everything is stopped, but the approved actions wait: {error}");
    }
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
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
    if !records::teams(&mut work)
        .await?
        .iter()
        .any(|known| known.id == team)
    {
        return Err(Problem::not_found());
    }
    gate::start_team(&mut work, team, owner.member.into(), shared.clock.now()).await?;
    work.commit().await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(state(&mut work).await?))
}
