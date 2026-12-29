//! The company chart: who reports to whom.

use std::cmp::Reverse;
use std::collections::HashMap;

use axum::{Extension, Json};
use growthos_domain::{AgentId, WorkspaceId};
use growthos_runtime::records::{self, Agent};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::problem::Problem;

/// The role that leads headquarters.
pub(crate) const CHIEF: &str = "Chief";

/// Everybody who works here, each once, in the group where the chart shows them.
#[derive(Serialize, ToSchema)]
pub(crate) struct Chart {
    /// How many agents there are.
    agents: usize,
    headquarters: Vec<ChartAgent>,
    /// They report to the owner and to no manager (R-10), whatever team they are in.
    auditors: Vec<ChartAgent>,
    /// The teams that work for every business.
    shared: Vec<ChartUnit>,
    /// One for each business, without those that were dropped. The largest first.
    businesses: Vec<ChartUnit>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChartUnit {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    /// The agent to whom they report. Null when that is the owner, or when `mixed` is true.
    #[schema(required)]
    reports_to: Option<String>,
    /// They report to different people, so only each agent says to whom.
    mixed: bool,
    /// Without its auditors, who stand apart. Empty when nobody else is in it.
    agents: Vec<ChartAgent>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ChartAgent {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
    /// Null when that is the owner.
    #[schema(required)]
    reports_to: Option<String>,
}

/// Who reports to whom.
#[utoipa::path(get, path = "/agents/chart", responses((status = 200, body = Chart)))]
pub(crate) async fn chart(Extension(shared): Extension<Shared>) -> Result<Json<Chart>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let all = records::agents(&mut work).await?;
    let teams = records::teams(&mut work).await?;
    let businesses = records::businesses(&mut work).await?;
    let names: HashMap<AgentId, String> = all
        .iter()
        .map(|agent| (agent.id, agent.name.clone()))
        .collect();
    let shown = |agent: &Agent| ChartAgent {
        id: agent.id.into(),
        name: agent.name.clone(),
        role: agent.role.clone(),
        face: agent.face.clone(),
        reports_to: agent.reports_to.and_then(|boss| names.get(&boss).cloned()),
    };
    let unit = |id: Uuid, name: &str, agents: &[&Agent]| {
        let boss = boss_of(agents);
        ChartUnit {
            id,
            name: name.to_owned(),
            reports_to: boss.flatten().and_then(|boss| names.get(&boss).cloned()),
            mixed: boss.is_none() && !agents.is_empty(),
            agents: agents.iter().map(|agent| shown(agent)).collect(),
        }
    };

    let (auditors, others): (Vec<_>, Vec<_>) = all.iter().partition(|agent| agent.is_auditor());
    let chief = others
        .iter()
        .find(|agent| agent.role == CHIEF && agent.business.is_none());
    let lead = chief.map(|chief| chief.team);
    let headquarters: Vec<_> = others
        .iter()
        .filter(|agent| Some(agent.team) == lead)
        .map(|agent| shown(agent))
        .collect();
    let auditors: Vec<_> = auditors.into_iter().map(shown).collect();

    let mut of_business: Vec<ChartUnit> = businesses
        .iter()
        .filter(|business| !business.dropped)
        .map(|business| {
            let id = Some(business.id);
            let agents: Vec<_> = others
                .iter()
                .filter(|agent| agent.business == id)
                .copied()
                .collect();
            unit(business.id.into(), &business.name, &agents)
        })
        .collect();
    // The largest first, and among equals the one that was there first.
    of_business.sort_by_key(|unit| (Reverse(unit.agents.len()), first(unit)));
    let mut shared: Vec<ChartUnit> = teams
        .iter()
        .filter(|team| team.business.is_none() && Some(team.id) != lead)
        .map(|team| {
            let agents: Vec<_> = others
                .iter()
                .filter(|agent| agent.team == team.id)
                .copied()
                .collect();
            unit(team.id.into(), &team.name, &agents)
        })
        // A team of auditors only is not a shared team.
        .filter(|unit| !unit.agents.is_empty())
        .collect();
    shared.sort_by_key(first);

    let in_units = shared.iter().chain(&of_business);
    let in_units: usize = in_units.map(|unit| unit.agents.len()).sum();
    Ok(Json(Chart {
        agents: headquarters.len() + auditors.len() + in_units,
        headquarters,
        auditors,
        shared,
        businesses: of_business,
    }))
}

/// The agent that has been in the unit for longest. Agents come in the order in which they were added.
fn first(unit: &ChartUnit) -> Option<Uuid> {
    unit.agents.first().map(|agent| agent.id)
}

/// To whom all of them report: an agent, or the owner (`Some(None)`). Nothing when it is not the same for
/// all. An agent who leads all the others here reports to somebody else, outside.
fn boss_of(agents: &[&Agent]) -> Option<Option<AgentId>> {
    let is_here = |boss: AgentId| agents.iter().any(|agent| agent.id == boss);
    let leads = |boss: Option<AgentId>| {
        agents.iter().all(|agent| {
            if boss == Some(agent.id) {
                !agent.reports_to.is_some_and(is_here)
            } else {
                agent.reports_to == boss
            }
        })
    };
    let mut bosses = agents.iter().map(|agent| agent.reports_to);
    bosses.find(|boss| leads(*boss))
}
