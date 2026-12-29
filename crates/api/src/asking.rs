//! The owner asks an agent, or whoever knows best, and sees what it does to find out.

use axum::{Extension, Json};
use growthos_domain::{AgentId, AnswerId, WorkspaceId};
use growthos_gate as gate;
use growthos_runtime::asking::{self, Answer, State};
use growthos_runtime::records::{self, Agent};
use growthos_runtime::tasks;
use growthos_runtime::written::{self, Need, Stands};
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::body::{Body, Id};
use crate::chart::CHIEF;
use crate::memory::plain;
use crate::problem::Problem;

/// How many of the last questions the page names.
const LATELY: i64 = 5;
/// So many questions of one talk are shown.
const TALK: i32 = 20;
/// The longest question, in letters. The page has the same limit.
const LONGEST: usize = 2_000;

/// Whom the owner can ask, and what was asked.
#[derive(Serialize, ToSchema)]
pub(crate) struct AskPage {
    /// Knows who knows. Null when there is none, and then the owner has to choose somebody.
    #[schema(required)]
    chief: Option<CanAnswer>,
    /// Everybody else, those of headquarters first.
    others: Vec<CanAnswer>,
    /// The newest first.
    lately: Vec<AskedLately>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct CanAnswer {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    role: String,
    /// The business it works for, when it works for one.
    #[schema(required)]
    about: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AskedLately {
    #[schema(value_type = String)]
    id: Uuid,
    question: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    asked_at: OffsetDateTime,
}

/// A question, and whoever is to answer it.
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewQuestion {
    text: String,
    /// The agent. Null for whoever knows best.
    #[schema(value_type = Option<String>, required)]
    to: Option<Uuid>,
    /// The answer that the owner asks more about. Null at the beginning of a talk.
    #[schema(value_type = Option<String>, required)]
    after: Option<Uuid>,
}

/// A question with what came of it, after those before it in the same talk.
#[derive(Serialize, ToSchema)]
pub(crate) struct Talk {
    /// The last question.
    #[schema(value_type = String)]
    id: Uuid,
    /// Where the last question stands.
    state: AnswerState,
    /// Who was asked last. Null for whoever knows best.
    #[schema(value_type = Option<String>, required)]
    to: Option<Uuid>,
    lines: Vec<TalkLine>,
    /// The task that the owner wants made of the answer before it. Null when the last thing was a question.
    #[schema(required)]
    task: Option<WrittenTask>,
    /// Where the answers come from (R-16), those of the last one first, each once.
    sources: Vec<AnswerSource>,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AnswerState {
    Looking,
    Answered,
    /// Nobody knows, and the last line says how to find out.
    Unknown,
    /// The last line says why there is no answer.
    Failed,
}

impl From<State> for AnswerState {
    fn from(state: State) -> Self {
        match state {
            State::Looking => Self::Looking,
            State::Answered => Self::Answered,
            State::Unknown => Self::Unknown,
            State::Failed => Self::Failed,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub(crate) struct TalkLine {
    /// Null when the owner says it, or nobody was there to answer.
    #[schema(required)]
    who: Option<Speaker>,
    kind: LineKind,
    text: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    at: OffsetDateTime,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum LineKind {
    Question,
    /// Something that an agent does to find out.
    Step,
    /// The answer, or that nobody knows, or how to find out.
    Answer,
    /// Why there is no answer, or no task.
    Failure,
    /// The title of a task that was made of the answer before it.
    Task,
}

/// A task that an agent makes of an answer.
#[derive(Serialize, ToSchema)]
pub(crate) struct WrittenTask {
    /// The answer that it comes from.
    #[schema(value_type = String)]
    from: Uuid,
    /// The agent that writes it and does it. Null when that one is gone.
    #[schema(required)]
    who: Option<Speaker>,
    state: WrittenState,
    /// Without a full stop. Null while it is written, and when nothing came of it.
    #[schema(required)]
    title: Option<String>,
    /// Why it needs the owner's yes. Empty when it does not.
    needs: Vec<NeedsYes>,
    /// The question that waits for the owner.
    #[schema(value_type = Option<String>, required)]
    question: Option<Uuid>,
    /// The task, when it started.
    #[schema(value_type = Option<String>, required)]
    task: Option<Uuid>,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum WrittenState {
    Writing,
    /// The last line says why there is no task.
    Failed,
    /// It waits for the owner's yes.
    Asked,
    /// The owner said yes, and it starts when that can no longer be undone.
    Agreed,
    /// The emergency stop came after the yes. The owner is asked again when the team starts.
    Stopped,
    Started,
    /// It does not start: the owner left it, or did not answer in time.
    Over,
}

/// Something in a task that always waits for the owner (R-01).
#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NeedsYes {
    Money,
    LiveTrade,
    Message,
    Publish,
}

impl From<Need> for NeedsYes {
    fn from(need: Need) -> Self {
        match need {
            Need::Money => Self::Money,
            Need::LiveTrade => Self::LiveTrade,
            Need::Message => Self::Message,
            Need::Publish => Self::Publish,
        }
    }
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Speaker {
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
}

#[derive(PartialEq, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnswerSource {
    /// In words, without a full stop.
    label: String,
    #[schema(required)]
    url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    updated_at: OffsetDateTime,
}

/// Whom the owner can ask, and what was asked lately.
#[utoipa::path(get, path = "/ask", responses((status = 200, body = AskPage)))]
pub(crate) async fn who_answers(
    Extension(shared): Extension<Shared>,
) -> Result<Json<AskPage>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let businesses = records::businesses(&mut work).await?;
    let agents = records::agents(&mut work).await?;
    let about = |agent: &Agent| {
        let business = businesses.iter().find(|one| Some(one.id) == agent.business);
        business.map(|business| business.name.clone())
    };
    let is_chief = |agent: &Agent| agent.role == CHIEF && agent.business.is_none();
    let show = |agent: &Agent| CanAnswer {
        id: agent.id.into(),
        name: agent.name.clone(),
        role: agent.role.clone(),
        about: about(agent),
    };
    let chief = agents.iter().find(|agent| is_chief(agent));
    let mut others: Vec<_> = agents
        .iter()
        .filter(|agent| chief.is_none_or(|chief| chief.id != agent.id))
        .map(show)
        .collect();
    others.sort_by(|one, other| (&one.about, &one.name).cmp(&(&other.about, &other.name)));
    let lately = asking::lately(&mut work, LATELY).await?;
    let lately = lately.into_iter().map(|one| AskedLately {
        id: one.id.into(),
        question: one.question,
        asked_at: one.asked_at,
    });
    Ok(Json(AskPage {
        chief: chief.map(show),
        others,
        lately: lately.collect(),
    }))
}

/// Asks. The answer comes later: `talk.line` tells of each step and of the end, by the id.
#[utoipa::path(post, path = "/ask", request_body = NewQuestion, responses((status = 200, body = Talk)))]
pub(crate) async fn ask(
    Extension(shared): Extension<Shared>,
    Body(NewQuestion { text, to, after }): Body<NewQuestion>,
) -> Result<Json<Talk>, Problem> {
    let text = text.trim();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if text.chars().count() > LONGEST || !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    let (to, after) = (to.map(AgentId::from), after.map(AnswerId::from));
    if let Some(to) = to {
        let agent = records::agent(&mut work, to).await?;
        agent.ok_or_else(Problem::not_found)?;
    }
    let after = match after {
        Some(after) => {
            let before = asking::answer(&mut work, after).await?;
            // What was asked about a question of an agent goes on there.
            let before = before.filter(|before| before.about.is_none());
            goes_on_from(&before.ok_or_else(Problem::not_found)?)
        }
        None => None,
    };
    let new = asking::New {
        question: text,
        asked: to,
        after,
        about: None,
    };
    let id = asking::ask(&mut work, new, shared.clock.now()).await?;
    let shown = show(&mut work, id, shared.clock.now()).await?;
    work.commit().await?;
    Ok(Json(shown))
}

/// Turns an answer into a task for whoever gave it. The agent writes it, and `talk.line` tells when that is over.
/// A task that moves money, publishes, writes to a real person or trades becomes a question first (R-01).
/// Pressed twice, it is one task.
#[utoipa::path(post, path = "/ask/{id}/task", params(("id" = String, Path)), responses((status = 200, body = Talk)))]
pub(crate) async fn make_task(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<Talk>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let answer = asking::answer(&mut work, id.into()).await?;
    let can = |answer: &Answer| {
        !answer.makes_task
            && answer.about.is_none()
            && matches!(answer.state, State::Answered | State::Unknown)
    };
    let answer = answer.filter(can).ok_or_else(Problem::not_found)?;
    let id = match going_on(&mut work, answer.id, now).await? {
        Some(before) => before,
        None => asking::make_task(&mut work, &answer, now).await?,
    };
    let shown = show(&mut work, id, now).await?;
    work.commit().await?;
    Ok(Json(shown))
}

/// The task that was made of an answer or is being made, unless nothing came of it.
async fn going_on(
    work: &mut Work,
    answer: AnswerId,
    now: OffsetDateTime,
) -> Result<Option<AnswerId>, Problem> {
    asking::hold(work, answer).await?;
    for task in asking::tasks_of(work, answer).await? {
        let stands = written::stands(work, &task, now).await?;
        if task.state == State::Looking || stands.is_some_and(|stands| stands != Stands::Over) {
            return Ok(Some(task.id));
        }
    }
    Ok(None)
}

/// One question with its answer, and what was asked before it in the same talk.
#[utoipa::path(get, path = "/ask/{id}", params(("id" = String, Path)), responses((status = 200, body = Talk)))]
pub(crate) async fn talk(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<Talk>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    show(&mut work, id.into(), shared.clock.now())
        .await
        .map(Json)
}

/// Where nothing was said there is nothing to ask more about.
fn goes_on_from(before: &Answer) -> Option<AnswerId> {
    if before.state == State::Failed {
        before.after
    } else {
        Some(before.id)
    }
}

/// What the owner asks an agent about its question.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct AskedBack {
    text: String,
}

/// What was said about a question before it is answered.
#[derive(Serialize, ToSchema)]
pub(crate) struct AboutQuestion {
    /// Null when nothing was asked.
    #[schema(required)]
    talk: Option<Talk>,
}

/// What the owner asked about a question, and what the agent said.
#[utoipa::path(get, path = "/questions/{id}/ask", params(("id" = String, Path)), responses((status = 200, body = AboutQuestion)))]
pub(crate) async fn asked_back(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<AboutQuestion>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let found = gate::question(&mut work, id.into(), shared.clock.now()).await?;
    found.ok_or_else(Problem::not_found)?;
    let talk = match asking::last_about(&mut work, id.into()).await? {
        Some(last) => Some(show(&mut work, last.id, shared.clock.now()).await?),
        None => None,
    };
    Ok(Json(AboutQuestion { talk }))
}

/// Asks whoever asked, before the owner answers. It is no answer, and the deadline stays where it is.
#[utoipa::path(post, path = "/questions/{id}/ask", params(("id" = String, Path)), request_body = AskedBack, responses((status = 200, body = Talk)))]
pub(crate) async fn ask_back(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(AskedBack { text }): Body<AskedBack>,
) -> Result<Json<Talk>, Problem> {
    let text = text.trim();
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if text.chars().count() > LONGEST || !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    let found = gate::question(&mut work, id.into(), now).await?;
    let (question, _) = found.ok_or_else(Problem::not_found)?;
    match question.state {
        gate::State::Open => {}
        gate::State::Expired(_) => return Err(Problem::question_expired()),
        gate::State::Answered(_) => return Err(Problem::already_answered()),
    }
    let before = asking::hold_last_about(&mut work, question.id).await?;
    // Only here does it stand, so another question does not push out one that failed.
    let after = before.and_then(|before| {
        if before.question == text {
            goes_on_from(&before)
        } else {
            Some(before.id)
        }
    });
    let new = asking::New {
        question: text,
        asked: Some(question.agent),
        after,
        about: Some(question.id),
    };
    let id = asking::ask(&mut work, new, now).await?;
    let shown = show(&mut work, id, now).await?;
    work.commit().await?;
    Ok(Json(shown))
}

async fn show(work: &mut Work, id: AnswerId, now: OffsetDateTime) -> Result<Talk, Problem> {
    let all = asking::talk(work, id, TALK).await?;
    let agents = records::agents(work).await?;
    let last = all.last().ok_or_else(Problem::not_found)?;
    let task = task(work, last, &agents, now).await?;
    // Whoever writes a task was not chosen by the owner.
    let asked = all.iter().rfind(|one| !one.makes_task);
    let to = asked.and_then(|one| one.asked).map(Uuid::from);
    let state = last.state.into();
    let mut sources = Vec::new();
    for one in all.iter().rev().flat_map(|answer| &answer.sources) {
        let source = AnswerSource {
            label: plain(&one.label),
            url: one.url.clone(),
            updated_at: one.at,
        };
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    Ok(Talk {
        id: id.into(),
        state,
        to,
        lines: all.iter().flat_map(|one| lines(one, &agents)).collect(),
        task,
        sources,
    })
}

/// The task that `last` is about, if it is about one.
async fn task(
    work: &mut Work,
    last: &Answer,
    agents: &[Agent],
    now: OffsetDateTime,
) -> Result<Option<WrittenTask>, Problem> {
    let Some(from) = last.after.filter(|_| last.makes_task) else {
        return Ok(None);
    };
    let (state, question, task) = match written::stands(work, last, now).await? {
        Some(Stands::Asked(question)) => (WrittenState::Asked, Some(question.into()), None),
        Some(Stands::Agreed(question)) => (WrittenState::Agreed, Some(question.into()), None),
        Some(Stands::Stopped) => (WrittenState::Stopped, None, None),
        Some(Stands::Started(task)) => (WrittenState::Started, None, Some(task.into())),
        Some(Stands::Over) => (WrittenState::Over, None, None),
        None if last.state == State::Looking => (WrittenState::Writing, None, None),
        None => (WrittenState::Failed, None, None),
    };
    let title = last
        .text
        .as_deref()
        .filter(|_| last.state == State::Answered);
    Ok(Some(WrittenTask {
        from: from.into(),
        who: last.asked.and_then(|id| speaker(agents, id.into())),
        state,
        title: title.map(plain),
        needs: last.needs.iter().copied().map(Into::into).collect(),
        question,
        task,
    }))
}

fn speaker(agents: &[Agent], id: Uuid) -> Option<Speaker> {
    let agent = agents.iter().find(|agent| Uuid::from(agent.id) == id);
    agent.map(|agent| Speaker {
        name: agent.name.clone(),
        role: agent.role.clone(),
        face: agent.face.clone(),
    })
}

fn lines(answer: &Answer, agents: &[Agent]) -> Vec<TalkLine> {
    let who = |id: Uuid| speaker(agents, id);
    let mut lines = Vec::new();
    if !answer.makes_task {
        lines.push(TalkLine {
            who: None,
            kind: LineKind::Question,
            text: answer.question.clone(),
            at: answer.asked_at,
        });
    }
    lines.extend(answer.steps.iter().map(|step| TalkLine {
        who: who(step.agent),
        kind: LineKind::Step,
        text: step.text.clone(),
        at: step.at,
    }));
    let kind = match answer.state {
        State::Failed => LineKind::Failure,
        _ if answer.makes_task => LineKind::Task,
        State::Looking | State::Answered | State::Unknown => LineKind::Answer,
    };
    let said = answer.text.iter().chain(&answer.way);
    lines.extend(
        said.zip(std::iter::repeat(answer.over_at.unwrap_or(answer.asked_at)))
            .map(|(text, at)| TalkLine {
                who: answer.agent.and_then(|id| who(id.into())),
                kind,
                text: text.clone(),
                at,
            }),
    );
    lines
}
