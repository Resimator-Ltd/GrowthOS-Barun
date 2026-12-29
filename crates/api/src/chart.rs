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
const CHIEF: &str = "Chief";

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
    /// The agent to whom most of them report. Null when that is the owner.
    #[schema(required)]
    reports_to: Option<String>,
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
    let shown = |agent: Agent| ChartAgent {
        id: agent.id.into(),
        reports_to: agent.reports_to.and_then(|boss| names.get(&boss).cloned()),
        name: agent.name,
        role: agent.role,
        face: agent.face,
    };

    let (auditors, others): (Vec<_>, Vec<_>) = all.into_iter().partition(Agent::is_auditor);
    let chief = others
        .iter()
        .find(|agent| agent.role == CHIEF && agent.business.is_none());
    let lead = chief.map(|chief| chief.team);
    let (headquarters, others): (Vec<_>, Vec<_>) = others
        .into_iter()
        .partition(|agent| Some(agent.team) == lead);
    let (of_business, of_none): (Vec<_>, Vec<_>) = others
        .into_iter()
        .partition(|agent| agent.business.is_some());

    let mut of_business: Vec<ChartUnit> =
        group(of_business, |agent| agent.business.map(Uuid::from))
            .into_iter()
            .filter_map(|(id, agents)| {
                let business = businesses.iter().find(|one| Uuid::from(one.id) == id)?;
                let agents: Vec<_> = agents.into_iter().map(shown).collect();
                (!business.dropped).then(|| unit(id, business.name.clone(), agents))
            })
            .collect();
    // The largest first, and among equals the one that was there first.
    of_business.sort_by_key(|unit| (Reverse(unit.agents.len()), first(unit)));
    let mut shared: Vec<ChartUnit> = group(of_none, |agent| Some(agent.team.into()))
        .into_iter()
        .filter_map(|(id, agents)| {
            let team = teams.iter().find(|one| Uuid::from(one.id) == id)?;
            let agents = agents.into_iter().map(shown).collect();
            Some(unit(id, team.name.clone(), agents))
        })
        .collect();
    shared.sort_by_key(first);

    let headquarters: Vec<_> = headquarters.into_iter().map(shown).collect();
    let auditors: Vec<_> = auditors.into_iter().map(shown).collect();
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

fn group(agents: Vec<Agent>, by: impl Fn(&Agent) -> Option<Uuid>) -> HashMap<Uuid, Vec<Agent>> {
    let mut groups: HashMap<Uuid, Vec<Agent>> = HashMap::new();
    for agent in agents {
        if let Some(id) = by(&agent) {
            groups.entry(id).or_default().push(agent);
        }
    }
    groups
}

/// A manager in the unit reports to somebody else, so that one does not count when others report to the
/// manager.
fn unit(id: Uuid, name: String, agents: Vec<ChartAgent>) -> ChartUnit {
    let mut count: Vec<(&str, usize)> = Vec::new();
    for boss in agents
        .iter()
        .filter_map(|agent| agent.reports_to.as_deref())
    {
        match count.iter_mut().find(|(name, _)| *name == boss) {
            Some((_, times)) => *times += 1,
            None => count.push((boss, 1)),
        }
    }
    // The first of them when two have as many.
    let most = count.iter().map(|(_, times)| *times).max();
    let boss = count.iter().find(|(_, times)| Some(*times) == most);
    ChartUnit {
        id,
        name,
        reports_to: boss.map(|(name, _)| (*name).to_owned()),
        agents,
    }
}
