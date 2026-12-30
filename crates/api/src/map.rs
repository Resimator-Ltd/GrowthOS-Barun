//! The city as a list: every place with its businesses, what waits for the owner and who works now.

use std::cmp::Reverse;

use axum::{Extension, Json};
use growthos_domain::{BusinessId, WorkspaceId};
use growthos_gate as gate;
use growthos_runtime::records::{self, Agent, Business, Health, Stage};
use growthos_runtime::tasks;
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::chart::CHIEF;
use crate::models::WorkPlace;
use crate::problem::Problem;
use crate::questions::{BusinessHealth, health};
use crate::stop::Standing;

/// Everything on the map. A dropped business is not on it, with all that is in it. Only its questions still
/// wait, as in the inbox.
#[derive(Serialize, ToSchema)]
pub(crate) struct Map {
    /// How many agents there are.
    agents: usize,
    /// How many of them are not stopped or paused (R-09). One that finishes a step still works.
    working: usize,
    /// How many businesses there are.
    businesses: usize,
    /// The businesses that are not launched yet.
    production: Vec<MapBusiness>,
    /// Only those with a business that was launched.
    industries: Vec<Industry>,
    /// The launched businesses that are in no industry.
    others: Vec<MapBusiness>,
    headquarters: Headquarters,
    /// What waits for the owner, the oldest first.
    decisions: Vec<Decision>,
    /// Who is at a task at this moment. Whoever began last comes first.
    now: Vec<AtWork>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Industry {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    businesses: Vec<MapBusiness>,
}

/// One that needs the owner most comes first, then by name.
#[derive(Serialize, ToSchema)]
pub(crate) struct MapBusiness {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    /// What it does. Null until somebody wrote it.
    #[schema(required)]
    line: Option<String>,
    /// Null until something measured it.
    #[schema(required)]
    health: Option<BusinessHealth>,
    stage: BusinessStage,
    running: BusinessRunning,
    paused: bool,
    agents: usize,
    /// How many of them are not stopped or paused.
    working: usize,
    teams: usize,
    /// How many wait for the owner.
    questions: usize,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
pub(crate) enum BusinessStage {
    Brief,
    Validating,
    Designing,
    Building,
    Launching,
    Selling,
    Growing,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BusinessRunning {
    None,
    Partly,
    Fully,
}

/// The team of the Chief, with the auditors.
#[derive(Serialize, ToSchema)]
pub(crate) struct Headquarters {
    agents: usize,
    questions: usize,
    #[schema(required)]
    chief: Option<Lead>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Lead {
    name: String,
    role: String,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Decision {
    #[schema(value_type = String)]
    id: Uuid,
    question: String,
    /// The business, or the team when it is about none.
    about: String,
    #[schema(value_type = Option<String>, required)]
    business: Option<Uuid>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct AtWork {
    name: String,
    role: String,
    title: String,
    #[schema(required)]
    business: Option<WorkPlace>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    since: OffsetDateTime,
}

/// The city as a list.
#[utoipa::path(get, path = "/map", responses((status = 200, body = Map)))]
pub(crate) async fn map(Extension(shared): Extension<Shared>) -> Result<Json<Map>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let standing = Standing::read(&mut work).await?;
    let everything = records::businesses(&mut work).await?;
    let businesses: Vec<_> = everything.iter().filter(|one| !one.dropped).collect();
    let is_there = |id: Option<BusinessId>| {
        id.is_none_or(|id| businesses.iter().any(|business| business.id == id))
    };
    let mut agents = records::agents(&mut work).await?;
    agents.retain(|agent| is_there(agent.business));
    let mut teams = records::teams(&mut work).await?;
    teams.retain(|team| is_there(team.business));
    let mut open = gate::inbox(&mut work, now, now).await?;
    open.retain(|one| matches!(one.state, gate::State::Open));
    let works = |agent: &Agent| !standing.stands_still(agent);

    let shown = |business: &Business| {
        let id = Some(business.id);
        MapBusiness {
            id: business.id.into(),
            name: business.name.clone(),
            line: business.summary.clone(),
            health: business.health.map(health),
            stage: stage(business.stage),
            running: running(business.running),
            paused: business.paused_at.is_some(),
            agents: agents.iter().filter(|one| one.business == id).count(),
            working: agents
                .iter()
                .filter(|one| one.business == id && works(one))
                .count(),
            teams: teams.iter().filter(|one| one.business == id).count(),
            questions: open.iter().filter(|one| one.business == id).count(),
        }
    };
    let mut in_order = businesses.clone();
    in_order.sort_by_key(|one| (Reverse(urgency(one.health)), one.name.to_lowercase()));
    let (production, launched): (Vec<_>, Vec<_>) = in_order
        .into_iter()
        .partition(|one| (one.stage as i16) < Stage::Launching as i16);
    let mut industries: Vec<Industry> = Vec::new();
    let mut others = Vec::new();
    for business in launched {
        let (Some(id), Some(name)) = (business.industry, &business.industry_name) else {
            others.push(shown(business));
            continue;
        };
        let id = Uuid::from(id);
        match industries.iter_mut().find(|industry| industry.id == id) {
            Some(industry) => industry.businesses.push(shown(business)),
            None => industries.push(Industry {
                id,
                name: name.clone(),
                businesses: vec![shown(business)],
            }),
        }
    }
    industries.sort_by_key(|industry| industry.name.to_lowercase());

    let business_of = |id: Option<BusinessId>| everything.iter().find(|one| Some(one.id) == id);
    let decisions = open
        .iter()
        .map(|one| {
            let about = match one.business {
                Some(_) => business_of(one.business).map(|business| business.name.clone()),
                None => {
                    let team = teams.iter().find(|team| team.id == one.team);
                    team.map(|team| team.name.clone())
                }
            };
            Ok(Decision {
                id: one.id.into(),
                question: one.question.clone(),
                about: about.ok_or_else(Problem::server_error)?,
                business: one.business.map(Uuid::from),
            })
        })
        .collect::<Result<_, Problem>>()?;
    let at_work = tasks::under_way(&mut work)
        .await?
        .into_iter()
        // One whose business was dropped is not on the map.
        .filter_map(|one| {
            let agent = agents.iter().find(|agent| agent.id == one.agent)?;
            is_there(one.business).then(|| AtWork {
                name: agent.name.clone(),
                role: agent.role.clone(),
                title: one.title,
                business: business_of(one.business).cloned().map(WorkPlace::from),
                since: one.since,
            })
        })
        .collect();
    Ok(Json(Map {
        agents: agents.len(),
        working: agents.iter().filter(|one| works(one)).count(),
        businesses: businesses.len(),
        production: production.into_iter().map(shown).collect(),
        industries,
        others,
        headquarters: headquarters(&agents, &open),
        decisions,
        now: at_work,
    }))
}

fn headquarters(agents: &[Agent], open: &[gate::Shown]) -> Headquarters {
    let chief = agents
        .iter()
        .find(|agent| agent.role == CHIEF && agent.business.is_none());
    let lead = chief.map(|chief| chief.team);
    Headquarters {
        agents: agents.iter().filter(|one| Some(one.team) == lead).count(),
        questions: open.iter().filter(|one| Some(one.team) == lead).count(),
        chief: chief.map(|chief| Lead {
            name: chief.name.clone(),
            role: chief.role.clone(),
        }),
    }
}

const fn urgency(health: Option<Health>) -> u8 {
    match health {
        Some(Health::Act) => 2,
        Some(Health::Watch) => 1,
        Some(Health::Good) | None => 0,
    }
}

pub(crate) const fn stage(stage: Stage) -> BusinessStage {
    match stage {
        Stage::Brief => BusinessStage::Brief,
        Stage::Validating => BusinessStage::Validating,
        Stage::Designing => BusinessStage::Designing,
        Stage::Building => BusinessStage::Building,
        Stage::Launching => BusinessStage::Launching,
        Stage::Selling => BusinessStage::Selling,
        Stage::Growing => BusinessStage::Growing,
    }
}

pub(crate) const fn running(running: records::Running) -> BusinessRunning {
    match running {
        records::Running::None => BusinessRunning::None,
        records::Running::Partly => BusinessRunning::Partly,
        records::Running::Fully => BusinessRunning::Fully,
    }
}
