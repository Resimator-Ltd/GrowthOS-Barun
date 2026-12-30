//! One agent: what it does now, what it did, what it may do alone, and pausing it.

use axum::{Extension, Json};
use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, WorkspaceId};
use growthos_gate::{self as gate, Noted};
use growthos_runtime::memory::{self, Kind};
use growthos_runtime::records::{self, Agent};
use growthos_runtime::tasks::{self, Brief, Proof, State};
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::memory::plain;
use crate::models::WorkPlace;
use crate::problem::Problem;
use crate::stop::Standing;

/// How many of the latest tasks the page shows.
const LATEST: i64 = 5;

/// How many lessons stand on the page. Memory has all of them.
const LESSONS: usize = 5;

/// An agent as its page shows it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OneAgent {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
    /// The business of its team, when it has one.
    #[schema(required)]
    business: Option<WorkPlace>,
    team: String,
    /// Since when it works here.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    since: OffsetDateTime,
    state: AgentStands,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    paused_at: Option<OffsetDateTime>,
    /// Then it stands still too, and goes on with its business.
    business_paused: bool,
    /// The oldest question of this agent that the owner can answer now.
    #[schema(required)]
    question: Option<AgentQuestion>,
    /// What it works on, also while it is paused or waits.
    #[schema(required)]
    task: Option<CurrentTask>,
    /// Its last task, when that failed and nothing came after it.
    #[schema(required)]
    stuck: Option<Stuck>,
    permission: PermissionLevel,
    /// Done this month, in Helsinki. A task is never done without proof (R-15).
    tasks_with_proof: i64,
    /// The latest first.
    tasks: Vec<BriefTask>,
    /// The latest lessons that are for this agent.
    learned: Vec<Learned>,
    /// Who checks its work.
    #[schema(required)]
    checker: Option<Colleague>,
}

/// A lesson, which stands on the Memory page too.
#[derive(Serialize, ToSchema)]
pub(crate) struct Learned {
    #[schema(value_type = String)]
    id: Uuid,
    text: String,
    /// Where it comes from, without a full stop.
    source: String,
}

/// What an agent does at this moment. The first of these that is true, from the top.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AgentStands {
    /// By the owner, alone or with its business.
    Paused,
    /// By the emergency stop (R-09).
    Stopped,
    /// For the owner's answer to `question`.
    Waiting,
    Stuck,
    Working,
    Idle,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct AgentQuestion {
    #[schema(value_type = String)]
    id: Uuid,
    question: String,
    recommendation: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CurrentTask {
    #[schema(value_type = String)]
    id: Uuid,
    title: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    started_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Stuck {
    #[schema(value_type = String)]
    task: Uuid,
    why: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BriefTask {
    #[schema(value_type = String)]
    id: Uuid,
    title: String,
    state: BriefState,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    started_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    finished_at: Option<OffsetDateTime>,
    /// The first proof in a few words, when it is done.
    #[schema(required)]
    proof: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum BriefState {
    /// Nobody goes on with it: its agent or its business is stopped or paused (R-09).
    Still,
    /// Also while it waits for something. The page of the task tells for what.
    Running,
    Done,
    Failed,
    SentBack,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Colleague {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
}

/// What an agent may do alone (R-02). Money, publishing, messages to real people and live trades wait
/// for the owner at every level (R-01).
#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PermissionLevel {
    Suggest,
    Ask,
    /// Act and report.
    Report,
    Act,
}

impl From<Permission> for PermissionLevel {
    fn from(permission: Permission) -> Self {
        match permission {
            Permission::Suggest => Self::Suggest,
            Permission::Ask => Self::Ask,
            Permission::ActAndReport => Self::Report,
            Permission::Act => Self::Act,
        }
    }
}

impl From<PermissionLevel> for Permission {
    fn from(level: PermissionLevel) -> Self {
        match level {
            PermissionLevel::Suggest => Self::Suggest,
            PermissionLevel::Ask => Self::Ask,
            PermissionLevel::Report => Self::ActAndReport,
            PermissionLevel::Act => Self::Act,
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub(crate) struct AgentChange {
    permission: PermissionLevel,
}

/// Which pause is to end.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ThisPause {
    /// The one of the agent or business that the owner looked at. So a start that comes late ends no newer pause.
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    pub(crate) paused_at: OffsetDateTime,
}

/// One agent.
#[utoipa::path(get, path = "/agents/{id}", params(("id" = String, Path)), responses((status = 200, body = OneAgent)))]
pub(crate) async fn agent(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<OneAgent>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    show(&mut work, id.into(), shared.clock.now())
        .await
        .map(Json)
}

/// Changes what an agent may do alone. It counts from its next step.
#[utoipa::path(patch, path = "/agents/{id}", params(("id" = String, Path)), request_body = AgentChange, responses((status = 200, body = OneAgent)))]
pub(crate) async fn change_agent(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(AgentChange { permission }): Body<AgentChange>,
) -> Result<Json<OneAgent>, Problem> {
    let (id, now) = (AgentId::from(id), shared.clock.now());
    let to = Permission::from(permission);
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let from = records::set_permission(&mut work, id, to).await?;
    let from = from.ok_or_else(Problem::not_found)?;
    if from != to {
        let what = Noted::Permission { from, to };
        gate::note(&mut work, owner.member.into(), id, what, now).await?;
    }
    save(work, id, now).await
}

/// Pauses an agent. It finishes the step that it is at, and begins no other.
#[utoipa::path(post, path = "/agents/{id}/pause", params(("id" = String, Path)), responses((status = 200, body = OneAgent)))]
pub(crate) async fn pause(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
) -> Result<Json<OneAgent>, Problem> {
    let (id, now) = (AgentId::from(id), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if records::pause(&mut work, id, now).await? {
        gate::note(&mut work, owner.member.into(), id, Noted::Paused, now).await?;
    }
    save(work, id, now).await
}

/// Lets a paused agent go on where it was.
#[utoipa::path(post, path = "/agents/{id}/resume", params(("id" = String, Path)), request_body = ThisPause, responses((status = 200, body = OneAgent)))]
pub(crate) async fn resume(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(ThisPause { paused_at }): Body<ThisPause>,
) -> Result<Json<OneAgent>, Problem> {
    let (id, now) = (AgentId::from(id), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if records::resume(&mut work, id, paused_at).await? {
        gate::note(&mut work, owner.member.into(), id, Noted::Resumed, now).await?;
    } else if records::agent(&mut work, id)
        .await?
        .is_some_and(|agent| agent.paused_at.is_some())
    {
        return Err(Problem::paused_again());
    }
    save(work, id, now).await
}

/// Saves what changed, and answers with the agent as it is then.
async fn save(mut work: Work, id: AgentId, now: OffsetDateTime) -> Result<Json<OneAgent>, Problem> {
    let shown = show(&mut work, id, now).await?;
    work.commit().await?;
    Ok(Json(shown))
}

/// What an agent does at this moment, and why.
pub(crate) struct Stand {
    pub(crate) state: AgentStands,
    question: Option<gate::Shown>,
    pub(crate) task: Option<Brief>,
    stuck: Option<Stuck>,
    latest: Vec<Brief>,
}

/// `question` is the one of this agent that has waited longest.
pub(crate) async fn where_is(
    work: &mut Work,
    agent: &Agent,
    standing: &Standing,
    question: Option<gate::Shown>,
) -> Result<Stand, Problem> {
    // Whoever is free is not at a task that stands still, and can be at something else.
    let is_free = !standing.is_paused(agent) && !standing.holds(agent.team);
    let mut open = tasks::unfinished(work, agent.id).await?.into_iter();
    let task = open.find(|one| !is_free || !standing.task_stands_still(&one.upcoming));
    let latest = tasks::latest(work, agent.id, LATEST).await?;
    let stuck = match latest.first() {
        Some(last) if task.is_none() && last.state == State::Failed => {
            last.remark.clone().map(|why| Stuck {
                task: last.id.into(),
                why,
            })
        }
        _ => None,
    };
    let state = if standing.is_paused(agent) {
        AgentStands::Paused
    } else if standing.holds(agent.team) {
        AgentStands::Stopped
    } else if question.is_some() {
        AgentStands::Waiting
    } else if stuck.is_some() {
        AgentStands::Stuck
    } else if task.is_some() {
        AgentStands::Working
    } else {
        AgentStands::Idle
    };
    Ok(Stand {
        state,
        question,
        task,
        stuck,
        latest,
    })
}

async fn show(work: &mut Work, id: AgentId, now: OffsetDateTime) -> Result<OneAgent, Problem> {
    let agent = records::agent(work, id).await?;
    let agent = agent.ok_or_else(Problem::not_found)?;
    let teams = records::teams(work).await?;
    let team = teams.into_iter().find(|team| team.id == agent.team);
    let team = team.ok_or_else(Problem::server_error)?;
    let businesses = records::businesses(work).await?;
    let business = businesses
        .into_iter()
        // A dropped one has no page to go back to.
        .find(|one| Some(one.id) == agent.business && !one.dropped);
    let business_paused = business.as_ref().is_some_and(|one| one.paused_at.is_some());
    let checker = match agent.checker {
        Some(id) => records::agent(work, id).await?.map(colleague),
        None => None,
    };
    let standing = Standing::read(work).await?;
    let asked = gate::oldest_question(work, id, now).await?;
    let Stand {
        state,
        question,
        task,
        stuck,
        latest,
    } = where_is(work, &agent, &standing, asked).await?;
    let own = latest.into_iter();
    let tasks = own.map(|task| brief(task, &standing)).collect();
    Ok(OneAgent {
        id: id.into(),
        name: agent.name,
        role: agent.role,
        face: agent.face,
        business: business.map(WorkPlace::from),
        team: team.name,
        since: agent.since,
        state,
        paused_at: agent.paused_at,
        business_paused,
        question: question.map(|asked| AgentQuestion {
            id: asked.id.into(),
            question: asked.question,
            recommendation: asked.recommendation,
        }),
        task: task.map(|task| CurrentTask {
            id: task.id.into(),
            title: task.title,
            started_at: task.started_at,
        }),
        stuck,
        permission: agent.permission.into(),
        tasks_with_proof: tasks::done_this_month(work, id, now).await?,
        tasks,
        learned: learned(work, id).await?,
        checker,
    })
}

async fn learned(work: &mut Work, id: AgentId) -> Result<Vec<Learned>, Problem> {
    let all = memory::for_agent(work, id).await?.into_iter();
    let lessons = all.filter(|one| one.kind == Kind::Lesson).take(LESSONS);
    Ok(lessons
        .map(|one| Learned {
            id: one.id.into(),
            source: plain(&one.source_label),
            text: one.text,
        })
        .collect())
}

fn colleague(agent: Agent) -> Colleague {
    Colleague {
        id: agent.id.into(),
        name: agent.name,
        role: agent.role,
        face: agent.face,
    }
}

fn brief(task: Brief, standing: &Standing) -> BriefTask {
    let stands_still = standing.task_stands_still(&task.upcoming);
    let state = match task.state {
        State::Running | State::Waiting if stands_still => BriefState::Still,
        State::Running | State::Waiting => BriefState::Running,
        State::Done => BriefState::Done,
        State::Failed => BriefState::Failed,
        State::SentBack => BriefState::SentBack,
    };
    let proof = task.proof.filter(|_| task.state == State::Done);
    BriefTask {
        id: task.id.into(),
        title: task.title,
        state,
        started_at: task.started_at,
        finished_at: task.finished_at,
        proof: proof.map(|proof| match proof {
            Proof::Number { value, label, .. } => format!("{value} {label}"),
            Proof::Link { label, .. } => label,
            Proof::Picture { alt_text, .. } => alt_text,
        }),
    }
}
