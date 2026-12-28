//! Example data, read from a file. The program itself holds none (docs/architecture/data-model.md).

use std::collections::HashMap;

use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, Currency, Money};
use growthos_store::Work;
use serde::Deserialize;
use time::OffsetDateTime;

use crate::records::{self, Health, NewAgent, NewBusiness, NewTeam, Running, Stage};

/// Why no example data was added.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the example data makes no sense: {0}")]
    Unreadable(#[from] serde_json::Error),
    #[error("the example data names {0:?}, which is not in it before that")]
    Unknown(String),
    #[error(transparent)]
    Store(#[from] growthos_store::Error),
}

#[derive(Deserialize)]
struct Example {
    industries: Vec<String>,
    businesses: Vec<ExampleBusiness>,
    teams: Vec<ExampleTeam>,
}

#[derive(Deserialize)]
struct ExampleBusiness {
    name: String,
    industry: Option<String>,
    step: ExampleStage,
    running: ExampleRunning,
    health: Option<ExampleHealth>,
}

#[derive(Clone, Copy, Deserialize)]
enum ExampleStage {
    Brief,
    Validating,
    Designing,
    Building,
    Launching,
    Selling,
    Growing,
}

#[derive(Clone, Copy, Deserialize)]
enum ExampleRunning {
    No,
    Partly,
    Fully,
}

#[derive(Clone, Copy, Deserialize)]
enum ExampleHealth {
    Good,
    Watch,
    Act,
}

impl From<ExampleHealth> for Health {
    fn from(health: ExampleHealth) -> Self {
        match health {
            ExampleHealth::Good => Self::Good,
            ExampleHealth::Watch => Self::Watch,
            ExampleHealth::Act => Self::Act,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExampleTeam {
    name: String,
    note: Option<String>,
    health: Option<ExampleHealth>,
    business: Option<String>,
    budget_cents: i64,
    /// Nothing when they report to the owner.
    reports_to: Option<String>,
    agents: Vec<ExampleAgent>,
}

#[derive(Deserialize)]
struct ExampleAgent {
    name: String,
    role: String,
}

const fn eur(cents: i64) -> Money {
    Money {
        cents,
        currency: Currency::EUR,
    }
}

fn find<T: Copy>(known: &HashMap<&str, T>, name: Option<&String>) -> Result<Option<T>, Error> {
    name.map(|name| {
        known
            .get(name.as_str())
            .copied()
            .ok_or_else(|| Error::Unknown(name.clone()))
    })
    .transpose()
}

/// Adds the industries, businesses, teams and agents of `file` to an empty workspace. Says whether
/// it did: one that has any of them stays as it is, so that nothing real gets mixed with it.
///
/// Every agent asks before it does anything, and may spend nothing.
///
/// # Errors
///
/// The file makes no sense, or the database refuses. Then `work` must be dropped.
pub async fn add(work: &mut Work, file: &str, now: OffsetDateTime) -> Result<bool, Error> {
    let example: Example = serde_json::from_str(file)?;
    records::keep_others_out(work).await?;
    if !records::is_empty(work).await? {
        return Ok(false);
    }
    let mut industries = HashMap::new();
    for name in &example.industries {
        industries.insert(name.as_str(), records::add_industry(work, name).await?);
    }
    let mut businesses = HashMap::new();
    for business in &example.businesses {
        let new = NewBusiness {
            industry: find(&industries, business.industry.as_ref())?,
            name: &business.name,
            stage: match business.step {
                ExampleStage::Brief => Stage::Brief,
                ExampleStage::Validating => Stage::Validating,
                ExampleStage::Designing => Stage::Designing,
                ExampleStage::Building => Stage::Building,
                ExampleStage::Launching => Stage::Launching,
                ExampleStage::Selling => Stage::Selling,
                ExampleStage::Growing => Stage::Growing,
            },
            running: match business.running {
                ExampleRunning::No => Running::None,
                ExampleRunning::Partly => Running::Partly,
                ExampleRunning::Fully => Running::Fully,
            },
            health: business.health.map(Health::from),
        };
        businesses.insert(
            business.name.as_str(),
            records::add_business(work, new).await?,
        );
    }
    let mut agents: HashMap<&str, AgentId> = HashMap::new();
    for team in &example.teams {
        let new = NewTeam {
            business: find(&businesses, team.business.as_ref())?,
            name: &team.name,
            note: team.note.as_deref(),
            health: team.health.map(Health::from),
            budget: eur(team.budget_cents),
        };
        let id = records::add_team(work, new).await?;
        for agent in &team.agents {
            // A manager is in the team too. No frame says to whom they report, so to the owner.
            let boss = team.reports_to.as_ref().filter(|boss| **boss != agent.name);
            let new = NewAgent {
                team: id,
                name: &agent.name,
                role: &agent.role,
                permission: Permission::Ask,
                reports_to: find(&agents, boss)?,
                checker: None,
                monthly_limit: eur(0),
            };
            agents.insert(&agent.name, records::add_agent(work, new, now).await?);
        }
    }
    Ok(true)
}
