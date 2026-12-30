//! The owner's inbox: the questions, their answers and Undo (R-06, R-07, R-08).

use std::collections::HashMap;

use axum::{Extension, Json};
use growthos_domain::{AgentId, BusinessId, QuestionId, TeamId, WorkspaceId};
use growthos_gate as gate;
use growthos_gate::{Became, Earlier, Progress, Stands, State, Undone};
use growthos_runtime::records;
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::problem::Problem;

/// Everything that the inbox shows.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Inbox {
    /// In the order of the page.
    open: Vec<OpenQuestion>,
    /// Those of the last day.
    expired: Vec<ExpiredQuestion>,
    /// Newest first. Also what is older than today and can still be undone.
    answered_today: Vec<AnsweredQuestion>,
    /// How many answers are kept as rules.
    rules: i64,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum QuestionFilter {
    Money,
    Start,
    Access,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
pub(crate) enum BusinessHealth {
    Good,
    Watch,
    Act,
}

/// What a question is about: a business, or a team without one, such as the idea factory.
#[derive(Clone, Serialize, ToSchema)]
pub(crate) struct About {
    /// Null when it is about none.
    #[schema(value_type = Option<String>, required)]
    business: Option<Uuid>,
    name: String,
    /// Its industry or how far it is, in words. Empty when nothing is known.
    note: String,
    /// Null until something measured it.
    health: Option<BusinessHealth>,
}

#[derive(Clone, Serialize, ToSchema)]
pub(crate) struct AskingAgent {
    name: String,
    role: String,
    face: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OpenQuestion {
    #[schema(value_type = String)]
    id: Uuid,
    filter: Option<QuestionFilter>,
    about: About,
    agent: AskingAgent,
    question: String,
    why: String,
    yes: String,
    no: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    asked_at: OffsetDateTime,
    /// Null when it waits as long as it takes.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    expires_at: Option<OffsetDateTime>,
    /// Goes on after "With no answer,".
    if_no_answer: String,
    /// What is not taken back of an earlier yes that was undone, in whole sentences. Null when
    /// nothing is left of it. Only then is an Undo finished.
    earlier: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExpiredQuestion {
    #[schema(value_type = String)]
    id: Uuid,
    about: About,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    expired_at: OffsetDateTime,
    /// Who asked what, and what happens with no answer. When something is left of an earlier yes, it
    /// says that instead.
    text: String,
    /// As for an open question.
    earlier: Option<String>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnsweredQuestion {
    #[schema(value_type = String)]
    id: Uuid,
    about: About,
    /// What was decided, in a few words and without a full stop.
    short: String,
    /// What was decided and what happens now, in whole sentences.
    text: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    answered_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    undo_until: OffsetDateTime,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Choice {
    Yes,
    No,
}

/// One question with everything there is to decide it, whatever became of it.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WholeQuestion {
    #[schema(value_type = String)]
    id: Uuid,
    about: About,
    agent: AskingAgent,
    question: String,
    /// What a yes does, in one whole sentence.
    recommendation: String,
    yes: String,
    no: String,
    why: String,
    cost: String,
    if_no_answer: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    asked_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime)]
    expires_at: Option<OffsetDateTime>,
    proof: Vec<ProofLink>,
    plan: Vec<PlanLine>,
    /// What came of the same question before, if it was ever asked.
    last_time: Option<String>,
    /// What "Always do this" would allow. Null when it may not be offered (R-05).
    always: Option<String>,
    answered: Option<WholeAnswer>,
    expired: Option<Expiry>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProofLink {
    label: String,
    url: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    updated_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct PlanLine {
    text: String,
    who: String,
    state: PlanState,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PlanState {
    Done,
    Doing,
    Next,
}

/// The answer to one question.
#[derive(Serialize, ToSchema)]
pub(crate) struct WholeAnswer {
    #[serde(flatten)]
    answered: AnsweredQuestion,
    choice: Choice,
    /// It is kept as a rule.
    always: bool,
}

/// When the time of a question ran out, and what happens then.
#[derive(Serialize, ToSchema)]
pub(crate) struct Expiry {
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    at: OffsetDateTime,
    text: String,
}

/// Who asks, and about what.
struct Names {
    agents: HashMap<AgentId, AskingAgent>,
    teams: HashMap<TeamId, About>,
    businesses: HashMap<BusinessId, About>,
}

pub(crate) const fn health(health: records::Health) -> BusinessHealth {
    match health {
        records::Health::Good => BusinessHealth::Good,
        records::Health::Watch => BusinessHealth::Watch,
        records::Health::Act => BusinessHealth::Act,
    }
}

impl Names {
    async fn read(work: &mut Work) -> Result<Self, Problem> {
        let agents = records::agents(work).await?.into_iter().map(|agent| {
            let names = AskingAgent {
                name: agent.name,
                role: agent.role,
                face: agent.face,
            };
            (agent.id, names)
        });
        let agents = agents.collect();
        let teams = records::teams(work).await?.into_iter().map(|team| {
            let about = About {
                business: None,
                name: team.name,
                note: team.note.unwrap_or_default(),
                health: team.health.map(health),
            };
            (team.id, about)
        });
        let teams = teams.collect();
        let businesses = records::businesses(work).await?.into_iter().map(|one| {
            let about = About {
                business: Some(one.id.into()),
                name: one.name,
                note: one
                    .industry_name
                    .unwrap_or_else(|| format!("{:?}", one.stage)),
                health: one.health.map(health),
            };
            (one.id, about)
        });
        Ok(Self {
            agents,
            teams,
            businesses: businesses.collect(),
        })
    }

    fn about(&self, shown: &gate::Shown) -> Result<About, Problem> {
        let known = match shown.business {
            Some(business) => self.businesses.get(&business),
            None => self.teams.get(&shown.team),
        };
        known.cloned().ok_or_else(Problem::server_error)
    }

    fn agent(&self, shown: &gate::Shown) -> Result<AskingAgent, Problem> {
        let known = self.agents.get(&shown.agent);
        known.cloned().ok_or_else(Problem::server_error)
    }
}

/// What happened with no answer, in the words that the owner was shown before (R-07).
fn expiry(shown: &gate::Shown, agent: &AskingAgent) -> String {
    let asked = format!(
        "{} ({}) asked: \"{}\"",
        agent.name, agent.role, shown.question
    );
    match shown.earlier {
        // What was shown before the first yes is not how things are now.
        Some(earlier) => format!("{asked} {}", left(earlier).1),
        None => format!("{asked} With no answer, {}", shown.if_no_answer),
    }
}

/// What an undo left behind, in a few words and in whole sentences.
const fn left(earlier: Earlier) -> (&'static str, &'static str) {
    match earlier {
        Earlier::BeingTakenBack => (
            "It is not taken back yet",
            "You said yes before and took it back. It is not taken back yet.",
        ),
        Earlier::Unsure => (
            "Nobody knows if it was taken back",
            "You said yes before and took it back. Nobody knows if that worked. Check it yourself.",
        ),
        Earlier::StillThere => (
            "It is still done",
            "You said yes before and took it back, but that did not work. It is still done.",
        ),
    }
}

/// When the actions of these questions start, such as "at 11:00" or "on Monday 28 December at 09:00".
async fn starts<'a>(
    work: &mut Work,
    shown: impl Iterator<Item = &'a gate::Shown>,
    now: OffsetDateTime,
) -> Result<HashMap<QuestionId, String>, Problem> {
    let (ids, times): (Vec<_>, Vec<_>) = shown
        .filter_map(|one| match &one.state {
            State::Answered(answer) => Some((one.id, answer.starts_at?)),
            State::Open | State::Expired(_) => None,
        })
        .unzip();
    let words: Vec<String> = sqlx::query_scalar(
        "select to_char(local, case when local::date = ($2 at time zone 'Europe/Helsinki')::date
                                    then '\"at\" HH24:MI'
                                    else '\"on\" FMDay FMDD FMMonth \"at\" HH24:MI' end)
           from unnest($1::timestamptz[]) with ordinality as given (at, place),
                lateral (select given.at at time zone 'Europe/Helsinki' as local) as there
          order by place",
    )
    .bind(times)
    .bind(now)
    .fetch_all(work.connection())
    .await?;
    Ok(ids.into_iter().zip(words).collect())
}

/// The words that were written before the answer, unless they are no longer true. `starts` is when the
/// action starts.
fn answered(
    shown: &gate::Shown,
    about: About,
    agent: &AskingAgent,
    answer: &gate::Answered,
    starts: Option<&String>,
) -> AnsweredQuestion {
    let (short, text) = match answer.became {
        Became::Counts(_) => (answer.short.as_str(), answer.text.as_str()),
        Became::NotDone => (
            "You said yes, and it did not work",
            "You said yes, and it did not work. It is not tried again by itself.",
        ),
        Became::Unsure => (
            "You said yes, and nobody knows if it was done",
            "You said yes, and it was started. Nobody knows if it was done. Check it yourself.",
        ),
        Became::Stopped => (
            "Stopped before it started",
            "Everything was stopped before this started. You are asked again when the team starts.",
        ),
        Became::GivenUp => (
            "You said yes, and it did not happen",
            "You said yes, and it was given up before it started. So it did not happen.",
        ),
        Became::Earlier(earlier) => left(earlier),
    };
    let mut text = text.to_owned();
    if let Some(starts) = starts {
        text = format!("{text} {} starts {starts}.", agent.name);
    }
    AnsweredQuestion {
        id: shown.id.into(),
        about,
        short: short.to_owned(),
        text,
        answered_at: answer.at,
        undo_until: answer.undo_until,
    }
}

/// When the owner's day began.
async fn start_of_day(work: &mut Work, now: OffsetDateTime) -> Result<OffsetDateTime, Problem> {
    Ok(
        sqlx::query_scalar("select date_trunc('day', $1, 'Europe/Helsinki')")
            .bind(now)
            .fetch_one(work.connection())
            .await?,
    )
}

async fn read_inbox(work: &mut Work, now: OffsetDateTime) -> Result<Inbox, Problem> {
    let since = start_of_day(work, now).await?;
    let all = gate::inbox(work, since, now).await?;
    let starts = starts(work, all.iter(), now).await?;
    // After the questions, so that whoever asked one is known.
    let names = Names::read(work).await?;
    let mut waiting = Vec::new();
    let mut expired = Vec::new();
    let mut answers = Vec::new();
    for shown in all {
        let about = names.about(&shown)?;
        match &shown.state {
            State::Open => waiting.push((shown, about)),
            State::Expired(at) => expired.push(ExpiredQuestion {
                id: shown.id.into(),
                expired_at: *at,
                text: expiry(&shown, &names.agent(&shown)?),
                earlier: shown.earlier.map(|earlier| left(earlier).1.to_owned()),
                about,
            }),
            State::Answered(answer) => answers.push(answered(
                &shown,
                about,
                &names.agent(&shown)?,
                answer,
                starts.get(&shown.id),
            )),
        }
    }
    // Without a deadline first, because `None` comes before any time.
    waiting.sort_by_key(|(shown, _)| (shown.expires_at, shown.asked_at));
    // Questions about one thing stand together, at the place of the first of them.
    let mut places = HashMap::new();
    for (shown, _) in &waiting {
        let next = places.len();
        places
            .entry((
                shown.business,
                shown.business.is_none().then_some(shown.team),
            ))
            .or_insert(next);
    }
    waiting.sort_by_key(|(shown, _)| {
        places[&(
            shown.business,
            shown.business.is_none().then_some(shown.team),
        )]
    });
    expired.sort_by_key(|one| std::cmp::Reverse(one.expired_at));
    answers.sort_by_key(|one| std::cmp::Reverse(one.answered_at));
    let open = waiting
        .into_iter()
        .map(|(shown, about)| {
            Ok(OpenQuestion {
                agent: names.agent(&shown)?,
                id: shown.id.into(),
                filter: shown.filter.map(|filter| match filter {
                    gate::Filter::Money => QuestionFilter::Money,
                    gate::Filter::Start => QuestionFilter::Start,
                    gate::Filter::Access => QuestionFilter::Access,
                }),
                about,
                question: shown.question,
                why: shown.why,
                yes: shown.yes,
                no: shown.no,
                asked_at: shown.asked_at,
                expires_at: shown.expires_at,
                if_no_answer: shown.if_no_answer,
                earlier: shown.earlier.map(|earlier| left(earlier).1.to_owned()),
            })
        })
        .collect::<Result<_, Problem>>()?;
    Ok(Inbox {
        open,
        expired,
        answered_today: answers,
        rules: gate::count_rules(work).await?,
    })
}

/// Everything that the inbox shows.
#[utoipa::path(get, path = "/questions", responses((status = 200, body = Inbox)))]
pub(crate) async fn inbox(Extension(shared): Extension<Shared>) -> Result<Json<Inbox>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(read_inbox(&mut work, shared.clock.now()).await?))
}

/// One question with everything there is to decide it.
#[utoipa::path(get, path = "/questions/{id}", params(("id" = String, Path)), responses((status = 200, body = WholeQuestion)))]
pub(crate) async fn question(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<WholeQuestion>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    Ok(Json(read_one(&mut work, id, shared.clock.now()).await?))
}

async fn read_one(
    work: &mut Work,
    id: Uuid,
    now: OffsetDateTime,
) -> Result<WholeQuestion, Problem> {
    let found = gate::question(work, id.into(), now).await?;
    let (shown, sources) = found.ok_or_else(Problem::not_found)?;
    let starts = starts(work, std::iter::once(&shown), now).await?;
    let names = Names::read(work).await?;
    let about = names.about(&shown)?;
    let agent = names.agent(&shown)?;
    let (mut answer, mut expired) = (None, None);
    // The first line of a plan is what the yes itself starts.
    let mut first = PlanState::Next;
    match &shown.state {
        State::Open => {}
        State::Expired(at) => {
            expired = Some(Expiry {
                at: *at,
                text: expiry(&shown, &agent),
            });
        }
        State::Answered(given) => {
            first = match given.became {
                Became::Counts(Progress::Done) | Became::Earlier(Earlier::StillThere) => {
                    PlanState::Done
                }
                Became::Counts(Progress::Doing) => PlanState::Doing,
                Became::Counts(Progress::Next)
                | Became::NotDone
                | Became::Unsure
                | Became::Stopped
                | Became::GivenUp
                | Became::Earlier(Earlier::BeingTakenBack | Earlier::Unsure) => PlanState::Next,
            };
            answer = Some(WholeAnswer {
                answered: answered(&shown, about.clone(), &agent, given, starts.get(&shown.id)),
                choice: if given.yes { Choice::Yes } else { Choice::No },
                always: given.always,
            });
        }
    }
    let states = std::iter::once(first).chain(std::iter::repeat(PlanState::Next));
    let last_time = match shown.earlier {
        Some(earlier) => Some(left(earlier).1.to_owned()),
        None => shown.last_time,
    };
    Ok(WholeQuestion {
        id,
        about,
        agent,
        question: shown.question,
        recommendation: shown.recommendation,
        yes: shown.yes,
        no: shown.no,
        why: shown.why,
        cost: shown.cost,
        if_no_answer: shown.if_no_answer,
        asked_at: shown.asked_at,
        expires_at: shown.expires_at,
        proof: sources
            .into_iter()
            .map(|source| ProofLink {
                label: source.label,
                url: source.url,
                updated_at: source.fetched_at,
            })
            .collect(),
        plan: shown
            .plan
            .into_iter()
            .zip(states)
            .map(|(line, state)| PlanLine {
                text: line.text,
                who: line.who,
                state,
            })
            .collect(),
        last_time,
        always: shown.always,
        answered: answer,
        expired,
    })
}

/// What the owner says to a question.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct OwnerAnswer {
    choice: Choice,
    /// "Always do this". Only with a yes, and only when it was offered (R-05).
    #[serde(default)]
    always: bool,
}

/// Answers a question. A yes approves exactly what was shown, and nothing else.
#[utoipa::path(post, path = "/questions/{id}/answer", params(("id" = String, Path)), request_body = OwnerAnswer, responses((status = 200, body = AnsweredQuestion)))]
pub(crate) async fn answer(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(said): Body<OwnerAnswer>,
) -> Result<Json<AnsweredQuestion>, Problem> {
    let said = match said.choice {
        Choice::Yes => gate::Answer::Yes {
            always: said.always,
        },
        Choice::No if said.always => return Err(Problem::unreadable()),
        Choice::No => gate::Answer::No,
    };
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    gate::answer(&mut work, id.into(), owner.member.into(), said, now).await?;
    let whole = read_one(&mut work, id, now).await?;
    work.commit().await?;
    let answer = whole.answered.ok_or_else(Problem::server_error)?;
    Ok(Json(answer.answered))
}

/// Takes an answer back within 10 minutes (R-08), and answers with the inbox as it is then.
#[utoipa::path(post, path = "/questions/{id}/undo", params(("id" = String, Path)), responses((status = 200, body = Inbox)))]
pub(crate) async fn undo(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
) -> Result<Json<Inbox>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let undone = gate::undo(&mut work, id.into(), owner.member.into(), now).await?;
    let inbox = read_inbox(&mut work, now).await?;
    // Also when the action stands: a rule that came with the answer has ended.
    work.commit().await?;
    match undone {
        Undone::Stands(Stands::Running) => Err(Problem::being_done()),
        Undone::Stands(Stands::Unsure) => Err(Problem::perhaps_done()),
        Undone::Stands(Stands::CannotReverse) => Err(Problem::done_for_good()),
        Undone::Before | Undone::Reversing(_) | Undone::StillThere => Ok(Json(inbox)),
    }
}
