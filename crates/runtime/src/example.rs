//! Example data, read from a file. The program itself holds none (docs/architecture/data-model.md).

use std::collections::HashMap;

use growthos_domain::gate::{Act, MoneyAct, Permission};
use growthos_domain::{AgentId, BudgetId, BusinessId, Currency, MemoryId, Money, TeamId};
use growthos_gate::{
    Action, Always, AlwaysFor, Deadline, Decided, Filter, NewQuestion, NoAnswer, Proof, Proposer,
    Step, propose,
};
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::memory::{self, Kind, NewMemory, Scope, Side, Source};
use crate::plan::{self, Miss, NewGoal, Reached};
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
    #[error("the example questions cannot be asked: {0}")]
    Gate(#[from] growthos_gate::Error),
}

#[derive(Deserialize)]
struct Example {
    /// The moment of the frames. All times move with it to the moment of loading.
    #[serde(with = "time::serde::rfc3339")]
    day: OffsetDateTime,
    industries: Vec<String>,
    businesses: Vec<ExampleBusiness>,
    teams: Vec<ExampleTeam>,
    questions: Vec<ExampleQuestion>,
    #[serde(default)]
    memory: Vec<ExampleMemory>,
    #[serde(default)]
    goals: Vec<ExampleGoal>,
    #[serde(default)]
    misses: Vec<ExampleMiss>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExampleGoal {
    business: String,
    /// Nothing for the goal of the whole business.
    team: Option<String>,
    text: String,
    target: i32,
    reached: i32,
    source: String,
    #[serde(with = "time::serde::rfc3339")]
    measured_at: OffsetDateTime,
}

/// There is no example of what went well, because that needs work with proof.
#[derive(Deserialize)]
struct ExampleMiss {
    business: String,
    team: String,
    text: String,
    learned: String,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExampleQuestion {
    agent: String,
    question: String,
    recommendation: String,
    why: String,
    /// What the page of the question adds to `why`.
    why_more: Option<String>,
    cost: String,
    cost_cents: i64,
    yes: String,
    no: String,
    after_yes: ExampleDecided,
    after_no: ExampleDecided,
    if_no_answer: String,
    kind: ExampleAbout,
    #[serde(with = "time::serde::rfc3339")]
    asked_at: OffsetDateTime,
    #[serde(default, with = "time::serde::rfc3339::option")]
    expires_at: Option<OffsetDateTime>,
    #[serde(default, with = "time::serde::rfc3339::option")]
    starts_at: Option<OffsetDateTime>,
    #[serde(default)]
    plan: Vec<ExampleStep>,
    #[serde(default)]
    proof: Vec<ExampleProof>,
    last_time: Option<String>,
    always: Option<ExampleAlways>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExampleMemory {
    kind: ExampleKind,
    text: String,
    source: String,
    #[serde(with = "time::serde::rfc3339")]
    date: OffsetDateTime,
    /// Nothing when the owner said it.
    by: Option<String>,
    /// Without a business and a role it is for everyone.
    business: Option<String>,
    role: Option<String>,
    disagrees_with: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
enum ExampleKind {
    You,
    Fact,
    Event,
    Method,
    Lesson,
}

#[derive(Deserialize)]
struct ExampleDecided {
    short: String,
    text: String,
}

#[derive(Deserialize)]
struct ExampleStep {
    text: String,
    who: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExampleProof {
    label: String,
    url: String,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

/// Moves inside the budget of the team.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExampleAlways {
    text: String,
    up_to_cents: i64,
}

/// What a yes would let the agent do.
#[derive(Clone, Copy, Deserialize, Serialize)]
enum ExampleAbout {
    Budget,
    Price,
    Start,
    SignIn,
}

/// What an example question is about. No service does it, so nothing ever comes of a yes to it.
#[derive(Deserialize, Serialize)]
struct Invented {
    about: ExampleAbout,
    /// The team that has it.
    budget: Uuid,
    cents: i64,
}

impl Action for Invented {
    const KIND: &'static str = "example";
    const REVERSIBLE: bool = false;

    fn act(&self) -> Act {
        match self.about {
            ExampleAbout::Budget => Act::Money(MoneyAct::RaiseBudget {
                budget: self.budget.into(),
            }),
            ExampleAbout::Price => Act::Message,
            ExampleAbout::Start => Act::Ordinary(Self::KIND.to_owned()),
            ExampleAbout::SignIn => Act::SecretChange,
        }
    }

    fn cost(&self) -> Money {
        eur(self.cents)
    }
}

const fn eur(cents: i64) -> Money {
    Money {
        cents,
        currency: Currency::EUR,
    }
}

fn find<T: Copy>(known: &HashMap<&str, T>, name: Option<&String>) -> Result<Option<T>, Error> {
    name.map(|name| found(known, name)).transpose()
}

fn found<T: Copy>(known: &HashMap<&str, T>, name: &str) -> Result<T, Error> {
    let there = known.get(name).copied();
    there.ok_or_else(|| Error::Unknown(name.to_owned()))
}

/// Adds the industries, businesses, teams, agents and questions of `file` to an empty workspace.
/// Says whether it did: one that has any of the first three stays as it is, so that nothing real gets
/// mixed with it.
///
/// Every agent asks before it does anything, and may spend nothing. The questions go through the
/// gate like any other.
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
    let mut teams = HashMap::new();
    let mut askers: HashMap<&str, Proposer> = HashMap::new();
    for team in &example.teams {
        let business = find(&businesses, team.business.as_ref())?;
        let new = NewTeam {
            business,
            name: &team.name,
            note: team.note.as_deref(),
            health: team.health.map(Health::from),
            budget: eur(team.budget_cents),
        };
        let id = records::add_team(work, new).await?;
        teams.insert(team.name.as_str(), id);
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
            let added = records::add_agent(work, new, now).await?;
            agents.insert(&agent.name, added);
            let asker = Proposer {
                agent: added,
                team: id,
                role: agent.role.clone(),
                business,
                permission: Permission::Ask,
            };
            askers.insert(&agent.name, asker);
        }
    }
    for question in &example.questions {
        let asker = askers
            .get(question.agent.as_str())
            .ok_or_else(|| Error::Unknown(question.agent.clone()))?;
        ask(work, question, asker, now - example.day).await?;
    }
    let mut kept: HashMap<&str, MemoryId> = HashMap::new();
    for one in &example.memory {
        let scope = match (find(&businesses, one.business.as_ref())?, &one.role) {
            (Some(business), _) => Scope::Business(business),
            (None, Some(role)) => Scope::Role(role.clone()),
            (None, None) => Scope::All,
        };
        let new = NewMemory {
            kind: match one.kind {
                ExampleKind::You => Kind::You,
                ExampleKind::Fact => Kind::Fact,
                ExampleKind::Event => Kind::Event,
                ExampleKind::Method => Kind::Method,
                ExampleKind::Lesson => Kind::Lesson,
            },
            text: &one.text,
            source: Source {
                label: &one.source,
                url: None,
                date: one.date + (now - example.day),
            },
            by: find(&agents, one.by.as_ref())?,
            scope: &scope,
            side: Side::Work,
        };
        let Some(id) = memory::remember(work, new).await? else {
            continue;
        };
        if let Some(other) = find(&kept, one.disagrees_with.as_ref())? {
            memory::disagree(work, id, other).await?;
        }
        kept.insert(&one.text, id);
    }
    plans(work, &example, &businesses, &teams, now - example.day).await?;
    Ok(true)
}

/// Sets the goals of the example and keeps what went wrong, with their times moved by `later`.
async fn plans(
    work: &mut Work,
    example: &Example,
    businesses: &HashMap<&str, BusinessId>,
    teams: &HashMap<&str, TeamId>,
    later: Duration,
) -> Result<(), Error> {
    for goal in &example.goals {
        let business = found(businesses, &goal.business)?;
        let team = find(teams, goal.team.as_ref())?;
        let at = goal.measured_at + later;
        let new = NewGoal {
            business,
            team,
            text: &goal.text,
            target: goal.target,
            by: None,
        };
        plan::set_goal(work, new, at).await?;
        let reached = Reached {
            amount: goal.reached,
            source: goal.source.clone(),
            at,
        };
        let all = plan::goals(work, business).await?;
        if let Some(set) = all.iter().find(|one| one.team == team) {
            plan::measure(work, set.id, &reached).await?;
        }
    }
    for miss in &example.misses {
        let new = Miss {
            business: found(businesses, &miss.business)?,
            team: found(teams, &miss.team)?,
            text: &miss.text,
            learned: Some(&miss.learned),
            task: None,
        };
        plan::went_wrong(work, new, miss.at + later).await?;
    }
    Ok(())
}

/// Asks one question of the example, with its times moved by `later`.
async fn ask(
    work: &mut Work,
    example: &ExampleQuestion,
    asker: &Proposer,
    later: Duration,
) -> Result<(), Error> {
    let budget = Uuid::from(asker.team);
    let why = match &example.why_more {
        Some(more) => format!("{} {more}", example.why),
        None => example.why.clone(),
    };
    let plan: Vec<_> = example
        .plan
        .iter()
        .map(|step| Step {
            text: &step.text,
            who: &step.who,
        })
        .collect();
    let proof: Vec<_> = example
        .proof
        .iter()
        .map(|proof| Proof {
            label: &proof.label,
            url: &proof.url,
            fetched_at: proof.updated_at + later,
        })
        .collect();
    let asks = NewQuestion {
        question: &example.question,
        recommendation: &example.recommendation,
        why: &why,
        cost: &example.cost,
        yes: &example.yes,
        no: &example.no,
        after_yes: example.after_yes.as_new(),
        after_no: example.after_no.as_new(),
        no_answer: NoAnswer {
            text: &example.if_no_answer,
            then: None,
        },
        deadline: match example.expires_at {
            Some(at) => Deadline::At(at + later),
            None => Deadline::None,
        },
        starts_at: example.starts_at.map(|at| at + later),
        filter: Some(match example.kind {
            ExampleAbout::Budget | ExampleAbout::Price => Filter::Money,
            ExampleAbout::Start => Filter::Start,
            ExampleAbout::SignIn => Filter::Access,
        }),
        plan: &plan,
        proof: &proof,
        last_time: example.last_time.as_deref(),
        always: example.always.as_ref().map(|always| Always {
            text: &always.text,
            scope: AlwaysFor::Agent,
            moves: Some((BudgetId::from(budget), eur(always.up_to_cents))),
        }),
    };
    let action = Invented {
        about: example.kind,
        budget,
        cents: example.cost_cents,
    };
    let key = format!("example {}", example.agent);
    propose(
        work,
        asker,
        &action,
        &key,
        Some(&asks),
        example.asked_at + later,
    )
    .await?;
    Ok(())
}

impl ExampleDecided {
    fn as_new(&self) -> Decided<'_> {
        Decided {
            short: &self.short,
            text: &self.text,
        }
    }
}
