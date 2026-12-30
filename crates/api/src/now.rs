//! One business at this moment: who does what, what the owner decided last, and pausing it.

use axum::{Extension, Json};
use growthos_domain::{BusinessId, WorkspaceId};
use growthos_gate::{self as gate, NotedBusiness};
use growthos_runtime::focus::{self, Undone};
use growthos_runtime::records::{self, Agent, Business};
use growthos_runtime::tasks;
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::agents::{AgentStands, ThisPause, where_is};
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::plan::{self, BusinessPlan};
use crate::problem::Problem;
use crate::stop::Standing;

/// What the tab "Now" shows.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BusinessNow {
    /// What the business does. Null until somebody wrote it.
    #[schema(required)]
    line: Option<String>,
    /// Since when it is paused. Null while it is not.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    paused_at: Option<OffsetDateTime>,
    /// What the owner decided last, of what still holds.
    #[schema(required)]
    decision: Option<LastDecision>,
    /// What the owner wants it to put first. Null until the owner set one.
    #[schema(required)]
    focus: Option<FocusNow>,
    /// Whoever leads the business stands first.
    team: Vec<TeamMember>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LastDecision {
    /// In a few words, without a full stop.
    text: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    decided_at: OffsetDateTime,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FocusNow {
    #[schema(value_type = String)]
    id: Uuid,
    text: String,
    #[serde(with = "time::serde::rfc3339")]
    #[schema(value_type = String, format = DateTime)]
    undo_until: OffsetDateTime,
}

/// What the owner wants a business to put first.
#[derive(Deserialize, ToSchema)]
pub(crate) struct FocusToSet {
    text: String,
}

/// Which focus is to be taken back.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ThisFocus {
    /// The one that the owner looked at. So an undo that comes late takes back no newer one.
    #[schema(value_type = String)]
    focus: Uuid,
}

/// The longest focus, in letters. It goes with every step of every agent of the business.
const LONGEST: usize = 500;

#[derive(Serialize, ToSchema)]
pub(crate) struct TeamMember {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    role: String,
    #[schema(required)]
    face: Option<String>,
    state: AgentStands,
    /// The task that it is at, also while it stands still.
    #[schema(required)]
    task: Option<String>,
}

pub(crate) async fn read(
    work: &mut Work,
    business: &Business,
    own: &[&Agent],
    standing: &Standing,
    now: OffsetDateTime,
) -> Result<BusinessNow, Problem> {
    let decision = gate::last_decision(work, business.id, now).await?;
    let focus = focus::current(work, business.id).await?;
    let mut in_order = own.to_vec();
    // Whoever reports to nobody in it leads it.
    in_order.sort_by_key(|one| {
        let boss = one.reports_to;
        own.iter().any(|other| Some(other.id) == boss)
    });
    // The oldest comes first, and all of them are read once.
    let mut open = gate::inbox(work, now, now).await?;
    open.retain(|one| matches!(one.state, gate::State::Open));
    let mut team = Vec::with_capacity(own.len());
    for agent in in_order {
        let question = open.iter().find(|one| one.agent == agent.id).cloned();
        let stand = where_is(work, agent, standing, question).await?;
        team.push(TeamMember {
            id: agent.id.into(),
            name: agent.name.clone(),
            role: agent.role.clone(),
            face: agent.face.clone(),
            state: stand.state,
            task: stand.task.map(|task| task.title),
        });
    }
    Ok(BusinessNow {
        line: business.summary.clone(),
        paused_at: business.paused_at,
        decision: decision.map(|answer| LastDecision {
            text: answer.short,
            decided_at: answer.at,
        }),
        focus: focus.map(|focus| FocusNow {
            id: focus.id.into(),
            text: focus.text,
            undo_until: focus.set_at + focus::UNDO,
        }),
        team,
    })
}

/// Pauses a business. Its agents finish the step that they are at and begin no other, and no shared team works
/// for it. What the owner approved already still happens.
#[utoipa::path(post, path = "/businesses/{id}/pause", params(("id" = String, Path)), responses((status = 200, body = BusinessPlan)))]
pub(crate) async fn pause_business(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
) -> Result<Json<BusinessPlan>, Problem> {
    let (id, now) = (BusinessId::from(id), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if records::pause_business(&mut work, id, now).await? {
        gate::note_business(
            &mut work,
            owner.member.into(),
            id,
            NotedBusiness::Paused,
            now,
        )
        .await?;
    }
    let page = plan::show(&mut work, id, now).await?;
    work.commit().await?;
    Ok(Json(page))
}

/// Lets a paused business go on where it was. An agent that is paused by itself stays so.
#[utoipa::path(post, path = "/businesses/{id}/resume", params(("id" = String, Path)), request_body = ThisPause, responses((status = 200, body = BusinessPlan)))]
pub(crate) async fn resume_business(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(ThisPause { paused_at }): Body<ThisPause>,
) -> Result<Json<BusinessPlan>, Problem> {
    let (id, now) = (BusinessId::from(id), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let is_new = records::resume_business(&mut work, id, paused_at).await?;
    if is_new {
        gate::note_business(
            &mut work,
            owner.member.into(),
            id,
            NotedBusiness::Resumed,
            now,
        )
        .await?;
    }
    let page = plan::show(&mut work, id, now).await?;
    if !is_new && page.is_paused() {
        return Err(Problem::paused_again());
    }
    work.commit().await?;
    Ok(Json(page))
}

/// Sets what a business puts first. Each of its agents reads it with the next step. The one before is kept.
#[utoipa::path(put, path = "/businesses/{id}/focus", params(("id" = String, Path)), request_body = FocusToSet, responses((status = 200, body = BusinessPlan)))]
pub(crate) async fn set_focus(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(FocusToSet { text }): Body<FocusToSet>,
) -> Result<Json<BusinessPlan>, Problem> {
    let (id, now, text) = (BusinessId::from(id), shared.clock.now(), text.trim());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if text.chars().count() > LONGEST || !tasks::says_something(&mut work, text).await? {
        return Err(Problem::unreadable());
    }
    // A business that is gone takes none.
    plan::show(&mut work, id, now).await?;
    if let Some(focus) = focus::set(&mut work, id, text, now).await? {
        let what = NotedBusiness::FocusSet(focus);
        gate::note_business(&mut work, owner.member.into(), id, what, now).await?;
    }
    let page = plan::show(&mut work, id, now).await?;
    work.commit().await?;
    Ok(Json(page))
}

/// Takes a focus back within 10 minutes. The one before counts again.
#[utoipa::path(post, path = "/businesses/{id}/focus/undo", params(("id" = String, Path)), request_body = ThisFocus, responses((status = 200, body = BusinessPlan)))]
pub(crate) async fn undo_focus(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(ThisFocus { focus }): Body<ThisFocus>,
) -> Result<Json<BusinessPlan>, Problem> {
    let (id, focus, now) = (BusinessId::from(id), focus.into(), shared.clock.now());
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    plan::show(&mut work, id, now).await?;
    match focus::undo(&mut work, id, focus, now).await? {
        Undone::Back => {}
        Undone::Changed => return Err(Problem::focus_changed()),
        Undone::TooLate => return Err(Problem::focus_stays()),
    }
    let what = NotedBusiness::FocusUndone(focus);
    gate::note_business(&mut work, owner.member.into(), id, what, now).await?;
    let page = plan::show(&mut work, id, now).await?;
    work.commit().await?;
    Ok(Json(page))
}
