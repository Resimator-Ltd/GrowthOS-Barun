//! What the company knows, where each thing came from, and what the owner can say about it.

use std::collections::HashMap;

use axum::{Extension, Json};
use growthos_domain::{AgentId, BusinessId, MemoryId, WorkspaceId};
use growthos_gate::{self as gate, Ending, Rule};
use growthos_runtime::memory::{self, Kind, Memory, NewMemory, Restored, Scope, Side, Source};
use growthos_runtime::{records, tasks};
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::problem::Problem;

/// Everything on the page.
#[derive(Serialize, ToSchema)]
pub(crate) struct MemoryPage {
    /// The newest first.
    all: Vec<OneMemory>,
    /// Two facts that disagree, by their ids, the older one first. No agent uses either.
    #[schema(value_type = Vec<Vec<String>>)]
    conflicts: Vec<[Uuid; 2]>,
    /// What can still come back (R-08). What was deleted last comes first.
    deleted: Vec<DeletedMemory>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OneMemory {
    #[schema(value_type = String)]
    id: Uuid,
    kind: MemoryKind,
    text: String,
    source: MemorySource,
    used_by: Audience,
    /// A rule that the owner gave with "Always do this". It cannot be corrected, only deleted, and then
    /// it ends at once (F33).
    is_rule: bool,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeletedMemory {
    #[schema(value_type = String)]
    id: Uuid,
    text: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    undo_until: OffsetDateTime,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MemoryKind {
    /// What the owner said about themselves.
    You,
    Fact,
    Event,
    Method,
    Lesson,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct MemorySource {
    /// In words, without a full stop.
    label: String,
    #[schema(required)]
    url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    date: OffsetDateTime,
    /// The agent that wrote it. Null when it was the owner.
    #[schema(required)]
    by: Option<Writer>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct Writer {
    name: String,
    role: String,
}

/// Who uses it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Audience {
    kind: AudienceKind,
    /// The agent, the business or the role. Null when everyone uses it.
    #[schema(required)]
    name: Option<String>,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AudienceKind {
    Agent,
    Business,
    Role,
    All,
}

/// What is true.
#[derive(Deserialize, ToSchema)]
pub(crate) struct Correction {
    text: String,
}

/// The other one of the two that the owner looked at.
#[derive(Deserialize, ToSchema)]
pub(crate) struct TheOther {
    #[schema(value_type = String)]
    other: Uuid,
}

/// What to do differently next time, and who should follow it.
#[derive(Deserialize, ToSchema)]
pub(crate) struct Lesson {
    text: String,
    who: Follower,
}

#[derive(Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Follower {
    /// The agent of the task.
    Agent,
    /// Everyone in the business of the task.
    Business,
    /// Everyone with the role of that agent.
    Role,
}

/// Who follows a lesson that was saved.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LessonSaved {
    used_by: Audience,
}

/// Everything that is remembered.
#[utoipa::path(get, path = "/memory", responses((status = 200, body = MemoryPage)))]
pub(crate) async fn memory(
    Extension(shared): Extension<Shared>,
) -> Result<Json<MemoryPage>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    show(&mut work, shared.clock.now()).await.map(Json)
}

/// Gives a memory other words. The old ones are kept.
#[utoipa::path(patch, path = "/memory/{id}", params(("id" = String, Path)), request_body = Correction, responses((status = 200, body = MemoryPage)))]
pub(crate) async fn correct(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(Correction { text }): Body<Correction>,
) -> Result<Json<MemoryPage>, Problem> {
    let (text, now) = (text.trim(), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    let done = memory::correct(&mut work, id.into(), text, None, now).await?;
    save(work, done, now).await
}

/// Deletes a memory. No agent uses it from now on, and it can come back for seven days. A rule ends, and
/// comes back only as a note that says so (F33).
#[utoipa::path(delete, path = "/memory/{id}", params(("id" = String, Path)), responses((status = 200, body = MemoryPage)))]
pub(crate) async fn delete(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
) -> Result<Json<MemoryPage>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    match gate::end_rule(&mut work, id.into(), owner.member.into(), now).await {
        Ok(Ending::Ended(rule)) => {
            keep_as_note(&mut work, rule, now).await?;
            return save(work, true, now).await;
        }
        // In another window, or with the answer that made it.
        Ok(Ending::Before) => return save(work, true, now).await,
        Err(gate::Error::Unknown) => {}
        Err(other) => return Err(other.into()),
    }
    let done = memory::delete(&mut work, id.into(), now).await?;
    // Deleted already, in another window, is what the owner wants.
    let done = done || memory::exists(&mut work, id.into()).await?;
    save(work, done, now).await
}

/// Brings a deleted memory back.
#[utoipa::path(post, path = "/memory/{id}/restore", params(("id" = String, Path)), responses((status = 200, body = MemoryPage)))]
pub(crate) async fn restore(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<MemoryPage>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let done = match memory::restore(&mut work, id.into(), now).await? {
        Restored::Back => true,
        Restored::TooLate => return Err(Problem::memory_gone()),
        Restored::NotDeleted => memory::exists(&mut work, id.into()).await?,
    };
    save(work, done, now).await
}

/// This one of two that disagree is right. The other one is deleted, and can come back for seven days.
#[utoipa::path(post, path = "/memory/{id}/right", params(("id" = String, Path)), request_body = TheOther, responses((status = 200, body = MemoryPage)))]
pub(crate) async fn right(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(TheOther { other }): Body<TheOther>,
) -> Result<Json<MemoryPage>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let (one, other) = (id.into(), other.into());
    let done = memory::is_right(&mut work, one, other, now).await?;
    settled(work, (one, other), done, now).await
}

/// Both of two that disagree are right, so agents use both.
#[utoipa::path(post, path = "/memory/{id}/both-right", params(("id" = String, Path)), request_body = TheOther, responses((status = 200, body = MemoryPage)))]
pub(crate) async fn both_right(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(TheOther { other }): Body<TheOther>,
) -> Result<Json<MemoryPage>, Problem> {
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let (one, other) = (id.into(), other.into());
    let done = memory::both_are_right(&mut work, one, other).await?;
    settled(work, (one, other), done, now).await
}

/// Another window can have settled it in another way, and then nothing is done.
async fn settled(
    mut work: Work,
    (one, other): (MemoryId, MemoryId),
    done: bool,
    now: OffsetDateTime,
) -> Result<Json<MemoryPage>, Problem> {
    if !done && memory::exists(&mut work, one).await? && memory::exists(&mut work, other).await? {
        return Err(Problem::memory_changed());
    }
    save(work, done, now).await
}

/// Saves what the owner wants to be done differently after a task.
#[utoipa::path(post, path = "/tasks/{id}/lesson", params(("id" = String, Path)), request_body = Lesson, responses((status = 200, body = LessonSaved)))]
pub(crate) async fn lesson(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
    Body(Lesson { text, who }): Body<Lesson>,
) -> Result<Json<LessonSaved>, Problem> {
    let text = text.trim();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let task = tasks::task(&mut work, id.into()).await?;
    let task = task.ok_or_else(Problem::not_found)?;
    let agent = records::agent(&mut work, task.agent).await?;
    let agent = agent.ok_or_else(Problem::server_error)?;
    if !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    let scope = match (who, task.business) {
        (Follower::Agent, _) => Scope::Agent(agent.id),
        (Follower::Business, Some(business)) => Scope::Business(business),
        // The page does not offer it for a task that is for no business.
        (Follower::Business, None) => return Err(Problem::unreadable()),
        (Follower::Role, _) => Scope::Role(agent.role),
    };
    let new = NewMemory {
        kind: Kind::Lesson,
        text,
        source: Source {
            label: "You wrote it on a task",
            url: None,
            date: shared.clock.now(),
        },
        by: None,
        scope: &scope,
        side: Side::Work,
    };
    memory::remember(&mut work, new).await?;
    let used_by = Names::read(&mut work).await?.audience(&scope)?;
    work.commit().await?;
    Ok(Json(LessonSaved { used_by }))
}

/// Puts a rule that has ended among what was deleted. Nothing makes it a rule again but a new yes, so its
/// words say what it is, to the owner and to an agent that reads it later.
async fn keep_as_note(work: &mut Work, rule: Rule, now: OffsetDateTime) -> Result<(), Problem> {
    let names = Names::read(work).await?;
    let new = NewMemory {
        kind: Kind::You,
        text: &format!("No longer a rule: {}", rule.text),
        source: Source {
            label: &names.answer_to(rule.asked_by)?,
            url: None,
            date: rule.made_at,
        },
        by: None,
        scope: &for_whom(&rule.scope),
        side: Side::Work,
    };
    if let Some(note) = memory::remember(work, new).await? {
        memory::delete(work, note, now).await?;
    }
    Ok(())
}

fn for_whom(scope: &gate::Scope) -> Scope {
    match scope {
        gate::Scope::Agent(id) => Scope::Agent(*id),
        gate::Scope::Business(id) => Scope::Business(*id),
        gate::Scope::Role(role) => Scope::Role(role.clone()),
    }
}

async fn save(
    mut work: Work,
    done: bool,
    now: OffsetDateTime,
) -> Result<Json<MemoryPage>, Problem> {
    if !done {
        return Err(Problem::not_found());
    }
    let page = show(&mut work, now).await?;
    work.commit().await?;
    Ok(Json(page))
}

struct Names {
    agents: HashMap<AgentId, (String, String)>,
    businesses: HashMap<BusinessId, String>,
}

impl Names {
    async fn read(work: &mut Work) -> Result<Self, Problem> {
        let agents = records::agents(work).await?.into_iter();
        let businesses = records::businesses(work).await?.into_iter();
        Ok(Self {
            agents: agents.map(|one| (one.id, (one.name, one.role))).collect(),
            businesses: businesses.map(|one| (one.id, one.name)).collect(),
        })
    }

    fn audience(&self, scope: &Scope) -> Result<Audience, Problem> {
        // The database lets nothing go that a memory names.
        let (kind, name) = match scope {
            Scope::Agent(id) => {
                let agent = self.agents.get(id).ok_or_else(Problem::server_error)?;
                (AudienceKind::Agent, Some(agent.0.clone()))
            }
            Scope::Business(id) => {
                let business = self.businesses.get(id).ok_or_else(Problem::server_error)?;
                (AudienceKind::Business, Some(business.clone()))
            }
            Scope::Role(role) => (AudienceKind::Role, Some(role.clone())),
            Scope::All => (AudienceKind::All, None),
        };
        Ok(Audience { kind, name })
    }

    fn answer_to(&self, agent: AgentId) -> Result<String, Problem> {
        let (name, role) = self.agents.get(&agent).ok_or_else(Problem::server_error)?;
        Ok(format!("Your answer to {name} ({role})"))
    }

    fn rule(&self, rule: Rule) -> Result<OneMemory, Problem> {
        Ok(OneMemory {
            id: rule.id.into(),
            kind: MemoryKind::You,
            text: rule.text,
            source: MemorySource {
                label: self.answer_to(rule.asked_by)?,
                url: None,
                date: rule.made_at,
                by: None,
            },
            used_by: self.audience(&for_whom(&rule.scope))?,
            is_rule: true,
        })
    }

    fn show(&self, one: Memory) -> Result<OneMemory, Problem> {
        let by = one.by.and_then(|id| self.agents.get(&id));
        Ok(OneMemory {
            id: one.id.into(),
            kind: match one.kind {
                Kind::You => MemoryKind::You,
                Kind::Fact => MemoryKind::Fact,
                Kind::Event => MemoryKind::Event,
                Kind::Method => MemoryKind::Method,
                Kind::Lesson => MemoryKind::Lesson,
            },
            used_by: self.audience(&one.scope)?,
            text: one.text,
            source: MemorySource {
                label: plain(&one.source_label),
                url: one.source_url,
                date: one.source_date,
                by: by.map(|(name, role)| Writer {
                    name: name.clone(),
                    role: role.clone(),
                }),
            },
            is_rule: false,
        })
    }
}

/// The page goes on after it.
pub(crate) fn plain(label: &str) -> String {
    label.trim().trim_end_matches('.').to_owned()
}

async fn show(work: &mut Work, now: OffsetDateTime) -> Result<MemoryPage, Problem> {
    let names = Names::read(work).await?;
    let all = memory::all(work).await?.into_iter();
    let mut all = all
        .map(|one| names.show(one))
        .collect::<Result<Vec<_>, _>>()?;
    // What counts is what the gate says. Memory only shows it.
    for rule in gate::rules_given(work).await? {
        all.push(names.rule(rule)?);
    }
    all.sort_by_key(|one| std::cmp::Reverse(one.source.date));
    let conflicts = memory::conflicts(work).await?.into_iter();
    let deleted = memory::deleted(work, now).await?.into_iter();
    Ok(MemoryPage {
        all,
        conflicts: conflicts
            .map(|(one, other)| [one.id.into(), other.id.into()])
            .collect(),
        deleted: deleted
            .map(|(one, undo_until)| DeletedMemory {
                id: one.id.into(),
                text: one.text,
                undo_until,
            })
            .collect(),
    })
}
