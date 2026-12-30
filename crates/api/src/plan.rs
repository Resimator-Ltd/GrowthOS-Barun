//! One business: what it wants to reach, what its teams do today, and what went well and wrong.

use std::collections::HashMap;

use axum::{Extension, Json};
use growthos_domain::{AgentId, BusinessId, TeamId, WorkspaceId};
use growthos_runtime::plan::{self, NewGoal, Outcome, Planned};
use growthos_runtime::records::{self, Agent, Stage};
use growthos_runtime::tasks::{self, State};
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::body::{Body, Id};
use crate::map::{BusinessRunning, BusinessStage, running, stage};
use crate::memory::plain;
use crate::now::{self, BusinessNow};
use crate::problem::Problem;
use crate::questions::{BusinessHealth, health};
use crate::stop::Standing;

/// The largest target that a goal can have. A figure above it is a slip of the finger.
const LARGEST: i32 = 1_000_000_000;

/// Everything on the page of a business, on its tabs "Now" and "Plan and results".
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BusinessPlan {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    /// Null while it is in no industry.
    #[schema(required)]
    industry: Option<InIndustry>,
    /// Whether it was launched.
    launched: bool,
    /// Null until something measured it.
    #[schema(required)]
    health: Option<BusinessHealth>,
    stage: BusinessStage,
    running: BusinessRunning,
    paused: bool,
    now: BusinessNow,
    agents: usize,
    /// How many of them are not stopped or paused (R-09).
    working: usize,
    /// What the whole business wants to reach. Null until somebody said it.
    #[schema(required)]
    goal: Option<PlanGoal>,
    /// Its own teams, and shared ones that work for it today.
    teams: Vec<TeamPlan>,
    week: WeekFigures,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct PlanGoal {
    text: String,
    target: i32,
    /// Null until something measured it.
    #[schema(required)]
    reached: Option<GoalReached>,
}

/// How far a goal is, who says so and when that was (R-17).
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GoalReached {
    amount: i32,
    source: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    updated_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct TeamPlan {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    #[schema(required)]
    goal: Option<PlanGoal>,
    /// What is not over, and then what ended today.
    plan: Vec<PlannedTask>,
    /// The last three, the newest first. As many as of what went wrong.
    wins: Vec<Win>,
    misses: Vec<MissShown>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct PlannedTask {
    #[schema(value_type = String)]
    id: Uuid,
    text: String,
    /// The agent that does it.
    who: String,
    state: PlannedState,
}

/// With what leads to its page.
#[derive(Serialize, ToSchema)]
pub(crate) struct InIndustry {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum PlannedState {
    /// Somebody is at it at this moment.
    Doing,
    Next,
    /// It waits for the owner.
    Waiting,
    SentBack,
    /// Its agent is stopped or paused (R-09).
    Still,
    Done,
    Failed,
}

/// What went well. Its task is done, with proof (R-15).
#[derive(Serialize, ToSchema)]
pub(crate) struct Win {
    text: String,
    #[schema(value_type = String)]
    task: Uuid,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct MissShown {
    text: String,
    #[schema(required)]
    learned: Option<String>,
}

/// Since Monday.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WeekFigures {
    done_with_proof: i64,
    /// By the owner, not by the checker.
    sent_back: i64,
}

/// What the owner wants the business to reach.
#[derive(Deserialize, ToSchema)]
pub(crate) struct GoalToSet {
    text: String,
    target: i32,
}

/// One business, with its plan and its results. A business that was dropped has none.
#[utoipa::path(get, path = "/businesses/{id}/plan", params(("id" = String, Path)), responses((status = 200, body = BusinessPlan)))]
pub(crate) async fn business_plan(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<BusinessPlan>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    show(&mut work, id.into(), shared.clock.now())
        .await
        .map(Json)
}

/// Sets the goal of the whole business. The one before is kept.
#[utoipa::path(put, path = "/businesses/{id}/goal", params(("id" = String, Path)), request_body = GoalToSet, responses((status = 200, body = BusinessPlan)))]
pub(crate) async fn set_goal(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(GoalToSet { text, target }): Body<GoalToSet>,
) -> Result<Json<BusinessPlan>, Problem> {
    let (business, now) = (BusinessId::from(id), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    // Whether it is there comes first.
    show(&mut work, business, now).await?;
    let text = text.trim();
    if !(1..=LARGEST).contains(&target) || !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    let new = NewGoal {
        business,
        team: None,
        text,
        target,
        by: None,
    };
    plan::set_goal(&mut work, new, now).await?;
    let page = show(&mut work, business, now).await?;
    work.commit().await?;
    Ok(Json(page))
}

impl BusinessPlan {
    pub(crate) const fn is_paused(&self) -> bool {
        self.paused
    }
}

pub(crate) async fn show(
    work: &mut Work,
    id: BusinessId,
    now: OffsetDateTime,
) -> Result<BusinessPlan, Problem> {
    let businesses = records::businesses(work).await?;
    let business = businesses
        .into_iter()
        .find(|one| one.id == id && !one.dropped)
        .ok_or_else(Problem::not_found)?;
    let standing = Standing::read(work).await?;
    let everybody = records::agents(work).await?;
    let mut goals: HashMap<Option<TeamId>, PlanGoal> = plan::goals(work, id)
        .await?
        .into_iter()
        .map(|goal| (goal.team, shown_goal(goal)))
        .collect();
    let today = plan::today(work, id, now).await?;
    let outcomes = plan::outcomes(work, id).await?;
    let agents: HashMap<AgentId, &Agent> = everybody.iter().map(|one| (one.id, one)).collect();
    let mut teams = Vec::new();
    for team in records::teams(work).await? {
        let of_team: Vec<_> = today.iter().filter(|one| one.team == team.id).collect();
        let came: Vec<_> = outcomes.iter().filter(|one| one.team == team.id).collect();
        // A shared team stands here only with what it does for this business.
        if team.business != Some(id) && of_team.is_empty() && came.is_empty() {
            continue;
        }
        teams.push(TeamPlan {
            id: team.id.into(),
            name: team.name,
            goal: goals.remove(&Some(team.id)),
            plan: of_team
                .into_iter()
                .map(|one| planned(one, &agents, &standing, business.paused_at.is_some()))
                .collect::<Result<_, _>>()?,
            wins: came.iter().filter_map(|one| win(one)).collect(),
            misses: came
                .iter()
                .filter(|one| !one.went_well)
                .map(|one| MissShown {
                    text: one.text.clone(),
                    learned: one.learned.clone(),
                })
                .collect(),
        });
    }
    let week = plan::this_week(work, id, now).await?;
    let own: Vec<_> = everybody
        .iter()
        .filter(|one| one.business == Some(id))
        .collect();
    let at_work = now::read(work, &business, &own, &standing, now).await?;
    Ok(BusinessPlan {
        id: id.into(),
        name: business.name,
        industry: business
            .industry
            .zip(business.industry_name)
            .map(|(id, name)| InIndustry {
                id: id.into(),
                name,
            }),
        launched: business.stage as i16 >= Stage::Launching as i16,
        health: business.health.map(health),
        stage: stage(business.stage),
        running: running(business.running),
        paused: business.paused_at.is_some(),
        now: at_work,
        agents: own.len(),
        working: own.iter().filter(|one| !standing.stands_still(one)).count(),
        goal: goals.remove(&None),
        teams,
        week: WeekFigures {
            done_with_proof: week.done,
            sent_back: week.sent_back_by_owner,
        },
    })
}

fn shown_goal(goal: plan::Goal) -> PlanGoal {
    PlanGoal {
        text: goal.text,
        target: goal.target,
        reached: goal.reached.map(|reached| GoalReached {
            amount: reached.amount,
            source: plain(&reached.source),
            updated_at: reached.at,
        }),
    }
}

fn planned(
    task: &Planned,
    agents: &HashMap<AgentId, &Agent>,
    standing: &Standing,
    is_paused: bool,
) -> Result<PlannedTask, Problem> {
    let agent = agents.get(&task.agent).ok_or_else(Problem::server_error)?;
    Ok(PlannedTask {
        id: task.id.into(),
        text: task.title.clone(),
        who: agent.name.clone(),
        state: match task.state {
            // Whoever finishes a step still works, also after a stop.
            State::Running if task.at_work => PlannedState::Doing,
            // A shared team goes on, but not with this.
            State::Running if is_paused || standing.stands_still(agent) => PlannedState::Still,
            State::Running => PlannedState::Next,
            State::Waiting => PlannedState::Waiting,
            State::SentBack => PlannedState::SentBack,
            State::Done => PlannedState::Done,
            State::Failed => PlannedState::Failed,
        },
    })
}

fn win(outcome: &Outcome) -> Option<Win> {
    let task = outcome.task.filter(|_| outcome.went_well)?;
    Some(Win {
        text: outcome.text.clone(),
        task: task.into(),
    })
}
