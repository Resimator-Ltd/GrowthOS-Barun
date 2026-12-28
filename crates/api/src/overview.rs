//! What Overview says beside the inbox. The rest comes with the phases that have the data.

use axum::{Extension, Json};
use growthos_domain::WorkspaceId;
use growthos_gate as gate;
use growthos_runtime::records::{self, Working};
use serde::Serialize;
use utoipa::ToSchema;

use crate::Shared;
use crate::problem::Problem;

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Overview {
    /// Without those that were dropped.
    businesses: i64,
    /// Without those that are paused, those of a dropped business, and after an emergency stop those of
    /// every team that was not started again.
    agents_working: i64,
    /// The agent that plans the owner's day, once there is one.
    #[schema(required)]
    chief: Option<Chief>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Chief {
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
}

/// How much there is.
#[utoipa::path(get, path = "/overview", responses((status = 200, body = Overview)))]
pub(crate) async fn overview(
    Extension(shared): Extension<Shared>,
) -> Result<Json<Overview>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    // After an emergency stop only the teams work that the owner started again (R-09).
    let stop = gate::last_stop(&mut work).await?;
    let working = stop
        .as_ref()
        .map_or(Working::Every, |stop| Working::Only(&stop.started));
    let facts = records::facts(&mut work, working).await?;
    Ok(Json(Overview {
        businesses: facts.businesses,
        agents_working: facts.agents_working,
        chief: facts.chief.map(|chief| Chief {
            name: chief.name,
            role: chief.role,
            face: chief.face,
        }),
    }))
}
