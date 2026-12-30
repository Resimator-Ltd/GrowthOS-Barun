//! One task: what the agent did, what proves it, and what the owner can say about it.

use axum::{Extension, Json};
use growthos_domain::{AgentId, TaskId, WorkspaceId};
use growthos_gate as gate;
use growthos_runtime::tasks::{self, Change, Proof, State, StepState, Task};
use growthos_runtime::{limit, records, run};
use growthos_store::{Error, Work};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::body::{Body, Id};
use crate::models::WorkPlace;
use crate::problem::Problem;
use crate::stop::Standing;

/// A task as its page shows it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OneTask {
    #[schema(value_type = String)]
    id: Uuid,
    title: String,
    why: String,
    state: TaskState,
    /// The question that waits for the owner, when the task does.
    #[schema(value_type = Option<String>, required)]
    question: Option<Uuid>,
    /// Which try this is. What the owner says goes to the try that the page showed.
    round: i32,
    /// The business, when it is for one.
    #[schema(required)]
    business: Option<WorkPlace>,
    /// Whether the agent works in that business. One of a shared team does not.
    is_in_business: bool,
    /// Nobody goes on with it: whoever is next, or its business, is stopped or paused (R-09).
    stands_still: bool,
    agent: Worker,
    /// Who looks at the work before it is done.
    checker: Worker,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    started_at: OffsetDateTime,
    /// When it was done or failed.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    finished_at: Option<OffsetDateTime>,
    /// Why it failed, in the words of the agent or its checker.
    #[schema(required)]
    failed: Option<String>,
    /// Known until the work is done, so also while the agent works on it again.
    #[schema(required)]
    sent_back: Option<SentBack>,
    steps: Vec<TaskStep>,
    /// Of this try. A task is never done without (R-15).
    proof: Vec<TaskProof>,
    cost: Cost,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TaskState {
    Running,
    /// For the owner's answer to `question`. A task that waits for anything else is running.
    Waiting,
    Done,
    Failed,
    SentBack,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Worker {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SentBack {
    /// What should change.
    text: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    at: OffsetDateTime,
    /// The checker does this too.
    by_owner: bool,
    /// Whether it can still be taken back: not when the checker sent it back, and not once the agent
    /// has begun.
    can_undo: bool,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct TaskStep {
    text: String,
    /// In words, such as "Erik, after Maya checks".
    who: String,
    state: TaskStepState,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum TaskStepState {
    Done,
    Doing,
    Next,
}

#[derive(Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum TaskProof {
    Number {
        /// Such as "40 of 40".
        value: String,
        /// What it counts.
        label: String,
        /// Where it is from (R-16).
        source: String,
        /// When it was read there (R-17).
        #[serde(rename = "updatedAt", with = "time::serde::rfc3339")]
        #[schema(value_type = String, format = DateTime)]
        updated_at: OffsetDateTime,
    },
    Link {
        /// What it opens.
        label: String,
        url: String,
    },
    Picture {
        /// What it shows, for whoever cannot see it.
        #[serde(rename = "altText")]
        alt_text: String,
        url: String,
    },
}

/// In whole cents (R-25).
#[derive(Serialize, ToSchema)]
pub(crate) struct Amount {
    cents: i64,
    currency: String,
}

/// Counted by Growth OS, never told by an agent.
#[derive(Serialize, ToSchema)]
pub(crate) struct Cost {
    ai: Amount,
    /// How long an agent was at it. Not the time in which it waited or everything was stopped.
    minutes: i64,
}

/// What should change.
#[derive(Deserialize, ToSchema)]
pub(crate) struct WhatToChange {
    text: String,
    /// The one of the task that the owner looked at.
    round: i32,
}

/// Which try the owner looked at.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ThisTry {
    round: i32,
}

/// One task.
#[utoipa::path(get, path = "/tasks/{id}", params(("id" = String, Path)), responses((status = 200, body = OneTask)))]
pub(crate) async fn task(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<OneTask>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let task = found(&mut work, id.into()).await?;
    show(&mut work, task, shared.clock.now()).await.map(Json)
}

/// Sends finished work back, with what should change. The agent begins again when the time for "Undo" is
/// over.
#[utoipa::path(post, path = "/tasks/{id}/send-back", params(("id" = String, Path)), request_body = WhatToChange, responses((status = 200, body = OneTask)))]
pub(crate) async fn send_back(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(WhatToChange { text, round }): Body<WhatToChange>,
) -> Result<Json<OneTask>, Problem> {
    let text = text.trim();
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let id = found(&mut work, id.into()).await?.id;
    if !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    let sent = run::send_back(&mut work, id, round, text, now).await;
    save(work, id, sent, now).await
}

/// Takes the sending back back, as long as the agent did not begin again.
#[utoipa::path(post, path = "/tasks/{id}/undo-send-back", params(("id" = String, Path)), request_body = ThisTry, responses((status = 200, body = OneTask)))]
pub(crate) async fn undo_send_back(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(ThisTry { round }): Body<ThisTry>,
) -> Result<Json<OneTask>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let task = found(&mut work, id.into()).await?;
    // Only the owner's own.
    if !run::can_undo(&task) {
        return Err(Problem::task_changed());
    }
    let undone = tasks::change(&mut work, task.id, round, Change::TakeBack, now).await;
    save(work, task.id, undone, now).await
}

/// Lets the agent try again after it failed.
#[utoipa::path(post, path = "/tasks/{id}/try-again", params(("id" = String, Path)), request_body = ThisTry, responses((status = 200, body = OneTask)))]
pub(crate) async fn try_again(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(ThisTry { round }): Body<ThisTry>,
) -> Result<Json<OneTask>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let id = found(&mut work, id.into()).await?.id;
    let again = run::try_again(&mut work, id, round, now).await;
    save(work, id, again, now).await
}

async fn found(work: &mut Work, id: TaskId) -> Result<Task, Problem> {
    tasks::task(work, id).await?.ok_or_else(Problem::not_found)
}

/// Saves what changed, and answers with the task as it is then.
async fn save(
    mut work: Work,
    id: TaskId,
    changed: Result<(), Error>,
    now: OffsetDateTime,
) -> Result<Json<OneTask>, Problem> {
    match changed {
        Ok(()) => {}
        // It is there, so it is in another try or somewhere else by now.
        Err(Error::Database(sqlx::Error::RowNotFound)) => return Err(Problem::task_changed()),
        Err(error) => return Err(error.into()),
    }
    let task = found(&mut work, id).await?;
    let shown = show(&mut work, task, now).await?;
    work.commit().await?;
    Ok(Json(shown))
}

async fn show(work: &mut Work, task: Task, now: OffsetDateTime) -> Result<OneTask, Problem> {
    let of_agent = records::agent(work, task.agent).await?;
    let is_checked = task.steps.iter().all(|one| one.state == StepState::Done);
    let next = if is_checked { task.checker } else { task.agent };
    let next = records::agent(work, next)
        .await?
        .ok_or_else(Problem::server_error)?;
    let standing = Standing::read(work).await?;
    let is_open = matches!(
        task.state,
        State::Running | State::Waiting | State::SentBack
    );
    let stands_still =
        is_open && standing.task_stands_still(&next, task.business, task.at_work.is_some());
    let agent = worker(work, task.agent).await?;
    let checker = worker(work, task.checker).await?;
    let business = match task.business {
        Some(id) => {
            let businesses = records::businesses(work).await?;
            // A dropped one has no page to go back to.
            let mut there = businesses.into_iter().filter(|one| !one.dropped);
            there.find(|one| one.id == id)
        }
        None => None,
    };
    let is_in_business =
        business.is_some() && of_agent.and_then(|agent| agent.business) == task.business;
    let can_undo = run::can_undo(&task);
    // The agent also waits while an action that nobody has to answer for has not run yet.
    let current = task.steps.iter().find(|one| one.state == StepState::Doing);
    let of_provider = task.limit_action.map(|(action, _)| action);
    let mut question = match (task.state, current.and_then(|one| one.action)) {
        (State::Waiting, Some(action)) => gate::open_question(work, action, now).await?,
        _ => None,
    };
    // Whoever is next at it may stand still at its monthly limit (R-26).
    if matches!(task.state, State::Waiting | State::SentBack) && question.is_none() {
        let is_checked = task.steps.iter().all(|one| one.state == StepState::Done);
        let next = if is_checked && task.state == State::Waiting {
            task.checker
        } else {
            task.agent
        };
        let own = limit::reached(work, next, now).await?;
        // Or the provider of its model is at its limit, and no other one can do the work.
        if let Some(action) = own.or(of_provider) {
            question = gate::open_question(work, action, now).await?;
        }
    }
    let minutes = task.minutes(now);
    let failed = task.remark.clone().filter(|_| task.state == State::Failed);
    // What the owner wrote is kept through every later try. What the checker wrote is the remark.
    let sent_back = match (task.owner_said, task.sent_back_at) {
        (Some(text), Some(at)) if task.sent_back_by.is_none() => Some((text, at, true)),
        (_, Some(at)) => task.remark.map(|text| (text, at, false)),
        (_, None) => None,
    };
    Ok(OneTask {
        id: task.id.into(),
        title: task.title,
        why: task.why,
        state: match task.state {
            State::Waiting | State::SentBack if question.is_some() => TaskState::Waiting,
            State::Running | State::Waiting => TaskState::Running,
            State::Done => TaskState::Done,
            State::Failed => TaskState::Failed,
            State::SentBack => TaskState::SentBack,
        },
        question: question.map(Uuid::from),
        round: task.round,
        business: business.map(WorkPlace::from),
        is_in_business,
        stands_still,
        agent,
        checker,
        started_at: task.started_at,
        finished_at: task.finished_at,
        failed,
        sent_back: sent_back.map(|(text, at, by_owner)| SentBack {
            text,
            at,
            by_owner,
            can_undo,
        }),
        steps: task
            .steps
            .into_iter()
            .map(|one| step(one, stands_still))
            .collect(),
        proof: task.proof.into_iter().map(proof).collect(),
        cost: Cost {
            ai: Amount {
                cents: task.ai_cost.cents,
                currency: task.ai_cost.currency.to_string(),
            },
            minutes,
        },
    })
}

async fn worker(work: &mut Work, id: AgentId) -> Result<Worker, Problem> {
    // The database lets no agent go whose task is still there.
    let agent = records::agent(work, id).await?;
    let agent = agent.ok_or_else(Problem::server_error)?;
    Ok(Worker {
        id: agent.id.into(),
        name: agent.name,
        role: agent.role,
        face: agent.face,
    })
}

fn step(step: tasks::Step, stands_still: bool) -> TaskStep {
    TaskStep {
        text: step.text,
        who: step.who,
        state: match step.state {
            StepState::Done => TaskStepState::Done,
            StepState::Doing if !stands_still => TaskStepState::Doing,
            StepState::Doing | StepState::Next => TaskStepState::Next,
        },
    }
}

fn proof(proof: Proof) -> TaskProof {
    match proof {
        Proof::Number {
            value,
            label,
            source,
            fetched_at,
        } => TaskProof::Number {
            value,
            label,
            source,
            updated_at: fetched_at,
        },
        Proof::Link { label, url } => TaskProof::Link { label, url },
        Proof::Picture { alt_text, url } => TaskProof::Picture { alt_text, url },
    }
}
