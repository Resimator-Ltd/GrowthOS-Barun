//! The owner asks an agent, or whoever knows best, and sees what it does to find out.

use axum::{Extension, Json};
use growthos_domain::{AgentId, AnswerId, WorkspaceId};
use growthos_runtime::asking::{self, Answer, State};
use growthos_runtime::records::{self, Agent};
use growthos_runtime::tasks;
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
    /// Why there is no answer.
    Failure,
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
            let before = before.ok_or_else(Problem::not_found)?;
            // Where nothing was said there is nothing to ask more about.
            if before.state == State::Failed {
                before.after
            } else {
                Some(after)
            }
        }
        None => None,
    };
    let id = asking::ask(&mut work, text, to, after, shared.clock.now()).await?;
    let shown = show(&mut work, id).await?;
    work.commit().await?;
    Ok(Json(shown))
}

/// One question with its answer, and what was asked before it in the same talk.
#[utoipa::path(get, path = "/ask/{id}", params(("id" = String, Path)), responses((status = 200, body = Talk)))]
pub(crate) async fn talk(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<Talk>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    show(&mut work, id.into()).await.map(Json)
}

async fn show(work: &mut Work, id: AnswerId) -> Result<Talk, Problem> {
    let all = asking::talk(work, id, TALK).await?;
    let agents = records::agents(work).await?;
    let last = all.last().ok_or_else(Problem::not_found)?;
    let (state, to) = (last.state.into(), last.asked.map(Uuid::from));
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
        sources,
    })
}

fn lines(answer: &Answer, agents: &[Agent]) -> Vec<TalkLine> {
    let who = |id: Uuid| {
        let agent = agents.iter().find(|agent| Uuid::from(agent.id) == id);
        agent.map(|agent| Speaker {
            name: agent.name.clone(),
            role: agent.role.clone(),
            face: agent.face.clone(),
        })
    };
    let mut lines = vec![TalkLine {
        who: None,
        kind: LineKind::Question,
        text: answer.question.clone(),
        at: answer.asked_at,
    }];
    lines.extend(answer.steps.iter().map(|step| TalkLine {
        who: who(step.agent),
        kind: LineKind::Step,
        text: step.text.clone(),
        at: step.at,
    }));
    let kind = match answer.state {
        State::Failed => LineKind::Failure,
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
