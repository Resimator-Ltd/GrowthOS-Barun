//! Which model does which work, what it costs, and how the owner chooses another one.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::pin::Pin;

use axum::{Extension, Json};
use growthos_domain::models::{Away, Model, Models, Offer, Prompt, Reply, Silence};
use growthos_domain::{AgentId, ChoiceId, Currency, ModelId, WorkspaceId};
use growthos_gate::{self as gate, Noted};
use growthos_runtime::choices::{self, Chosen, Quiet, Refused, Used};
use growthos_runtime::records::{self, Agent};
use growthos_store::Work;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::problem::Problem;

/// Everything on the page of all models. What they cost is of this month.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AllModels {
    /// Nothing yet is an empty list. Each currency stands by itself, because nobody can add them.
    cost: Vec<Spent>,
    /// By provider and name.
    models: Vec<OneModel>,
    providers: Vec<OneProvider>,
    /// Which model does which work, by agent and kind.
    work: Vec<AgentWork>,
}

/// An exact amount.
#[derive(Clone, Serialize, ToSchema)]
pub(crate) struct Spent {
    /// In millionths of a cent, because most calls cost less than one.
    pub(crate) millionths: i64,
    pub(crate) currency: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OneModel {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    provider: String,
    hosted_in_eu: bool,
    /// False for a decision model, which only picks (R-21).
    writes: bool,
    /// The kinds of work that it does, without those for which it is the backup.
    used_for: Vec<String>,
    is_backup: bool,
    /// How many agents work with it.
    agents: usize,
    cost: Vec<Spent>,
    /// Since when it does not answer. Null when it answered the last time.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    quiet_since: Option<OffsetDateTime>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OneProvider {
    name: String,
    /// How many of its models do work or are a backup.
    in_use: usize,
    cost: Vec<Spent>,
    /// Since when none of those that were asked answers. Null when one answered the last time.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    quiet_since: Option<OffsetDateTime>,
    /// How many agents work with their backups because of that.
    on_backup: usize,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentWork {
    #[schema(value_type = String)]
    agent: Uuid,
    name: String,
    role: String,
    /// Null for an agent of no single business.
    #[schema(required)]
    business: Option<WorkPlace>,
    kind: String,
    model: String,
    backup: String,
    /// Of this kind of work, with whatever model.
    cost: Vec<Spent>,
}

/// A business, with what leads to its page.
#[derive(Clone, Serialize, ToSchema)]
pub(crate) struct WorkPlace {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
}

impl From<records::Business> for WorkPlace {
    fn from(business: records::Business) -> Self {
        Self {
            id: business.id.into(),
            name: business.name,
        }
    }
}

/// The models of one agent.
#[derive(Serialize, ToSchema)]
pub(crate) struct AgentModels {
    /// Of this month.
    cost: Vec<Spent>,
    work: Vec<KindOfWork>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct KindOfWork {
    /// Names what the owner looks at, so that nothing newer is changed.
    #[schema(value_type = String)]
    choice: Uuid,
    kind: String,
    personal_data: bool,
    #[schema(value_type = String)]
    model: Uuid,
    #[schema(value_type = String)]
    backup: Uuid,
    /// Of this month.
    cost: Vec<Spent>,
    /// Every model that writes, also the ones that may not do this work.
    options: Vec<ModelOption>,
    /// Until when the owner can take this choice back. Null when it cannot be.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    undo_until: Option<OffsetDateTime>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelOption {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    provider: String,
    hosted_in_eu: bool,
    /// Why it may not do this work. Null when it may.
    #[schema(required)]
    refused: Option<WhyNot>,
    /// What it cost for this kind of work this month.
    cost: Vec<Spent>,
    /// What this month's work of this kind would have cost with it. Null when there was none.
    #[schema(required)]
    would_cost: Option<Spent>,
}

#[derive(Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum WhyNot {
    /// The work holds personal data, and this model may not see any (R-20).
    PersonalData,
    /// It is paid in another currency than the limit of the agent.
    Currency,
}

/// The models that the owner takes for one kind of work.
#[derive(Deserialize, ToSchema)]
pub(crate) struct OtherModels {
    /// The choice that the owner looked at.
    #[schema(value_type = String)]
    choice: Uuid,
    #[schema(value_type = String)]
    model: Uuid,
    #[schema(value_type = String)]
    backup: Uuid,
}

/// The choice that the owner takes back.
#[derive(Deserialize, ToSchema)]
pub(crate) struct ThisChoice {
    #[schema(value_type = String)]
    choice: Uuid,
}

/// Every model with what it does and costs.
#[utoipa::path(get, path = "/models", responses((status = 200, body = AllModels)))]
pub(crate) async fn models(
    Extension(shared): Extension<Shared>,
) -> Result<Json<AllModels>, Problem> {
    let Offers(offers) = offers(&shared).await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let chosen = choices::all(&mut work).await?;
    let used = choices::used_this_month(&mut work, shared.clock.now()).await?;
    let providers = by_provider(&offers, &chosen);
    let mut groups: Vec<_> = offers.iter().map(|one| vec![one.model.id]).collect();
    groups.extend(providers.iter().map(|(_, in_use)| in_use.clone()));
    let mut quiet = choices::quiet(&mut work, &groups).await?;
    let of_providers = quiet.split_off(offers.len());
    let agents = records::agents(&mut work).await?;
    let businesses: HashMap<_, _> = records::businesses(&mut work)
        .await?
        .into_iter()
        .map(|one| (one.id, one.name))
        .collect();
    let name = |id: ModelId| {
        let offer = offers.iter().find(|one| one.model.id == id);
        offer
            .map(|one| one.name.clone())
            .ok_or_else(Problem::server_error)
    };
    let mut rows = Vec::with_capacity(chosen.len());
    for agent in &agents {
        for one in chosen.iter().filter(|one| one.agent == agent.id) {
            rows.push(AgentWork {
                agent: agent.id.into(),
                name: agent.name.clone(),
                role: agent.role.clone(),
                business: agent.business.and_then(|id| {
                    let name = businesses.get(&id)?.clone();
                    Some(WorkPlace {
                        id: id.into(),
                        name,
                    })
                }),
                kind: one.kind.clone(),
                model: name(one.model)?,
                backup: name(one.backup)?,
                cost: sum(used.iter().filter(|call| is_of(call, one))),
            });
        }
    }
    Ok(Json(AllModels {
        cost: sum(&used),
        models: offers
            .iter()
            .zip(quiet)
            .map(|(offer, quiet)| one_model(offer, &chosen, &used, quiet.as_ref()))
            .collect(),
        providers: providers
            .into_iter()
            .zip(of_providers)
            .map(|((name, in_use), quiet)| {
                one_provider(name, &in_use, quiet.as_ref(), (&offers, &chosen, &used))
            })
            .collect(),
        work: rows,
    }))
}

/// The models of one agent, and the ones that it could have.
#[utoipa::path(get, path = "/agents/{id}/models", params(("id" = String, Path)), responses((status = 200, body = AgentModels)))]
pub(crate) async fn agent_models(
    Extension(shared): Extension<Shared>,
    Id(id): Id,
) -> Result<Json<AgentModels>, Problem> {
    let offers = offers(&shared).await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    show(&offers, &mut work, id.into(), shared.clock.now())
        .await
        .map(Json)
}

/// Takes other models for one kind of work, from the agent's next task on. It can be undone for ten minutes.
#[utoipa::path(put, path = "/agents/{id}/models", params(("id" = String, Path)), request_body = OtherModels, responses((status = 200, body = AgentModels)))]
pub(crate) async fn change_models(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(OtherModels {
        choice,
        model,
        backup,
    }): Body<OtherModels>,
) -> Result<Json<AgentModels>, Problem> {
    let (agent, seen, now) = (AgentId::from(id), choice.into(), shared.clock.now());
    let offers = offers(&shared).await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    is_of_agent(&mut work, agent, seen).await?;
    let pair = (model.into(), backup.into());
    let made = choices::change(&mut work, &offers, seen, pair, now).await?;
    note(&mut work, &owner, agent, (seen, made), now).await?;
    let page = show(&offers, &mut work, agent, now).await?;
    work.commit().await?;
    Ok(Json(page))
}

/// Brings back the models before this choice, within ten minutes.
#[utoipa::path(post, path = "/agents/{id}/models/undo", params(("id" = String, Path)), request_body = ThisChoice, responses((status = 200, body = AgentModels)))]
pub(crate) async fn undo_models(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(ThisChoice { choice }): Body<ThisChoice>,
) -> Result<Json<AgentModels>, Problem> {
    let (agent, made, now) = (AgentId::from(id), choice.into(), shared.clock.now());
    let offers = offers(&shared).await?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    is_of_agent(&mut work, agent, made).await?;
    let back = choices::undo(&mut work, &offers, made, now).await?;
    note(&mut work, &owner, agent, (made, back), now).await?;
    let page = show(&offers, &mut work, agent, now).await?;
    work.commit().await?;
    Ok(Json(page))
}

impl From<Refused> for Problem {
    fn from(refused: Refused) -> Self {
        match refused {
            Refused::Store(error) => error.into(),
            Refused::Away => Self::server_error(),
            Refused::Unknown(_) | Refused::SameModel => Self::unreadable(),
            Refused::PersonalData(_) | Refused::Currency(_) => Self::model_refused(),
            Refused::NoAgent => Self::not_found(),
            Refused::Changed => Self::models_changed(),
            Refused::TooLate => Self::choice_stays(),
        }
    }
}

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The models as they were read before the work began. Whoever reads them inside it needs a second
/// connection to the database, and with many pages at once there is none left. The router looks again before
/// it asks a model (R-20).
pub(crate) struct Offers(pub(crate) Vec<Offer>);

impl Models for Offers {
    fn all(&self) -> Later<'_, Result<Vec<Offer>, Away>> {
        Box::pin(async { Ok(self.0.clone()) })
    }

    fn about(&self, id: ModelId) -> Later<'_, Result<Option<Model>, Away>> {
        let mut writing = self.0.iter().filter(|one| one.writes);
        let model = writing.find(|one| one.model.id == id);
        let model = model.map(|one| one.model.clone());
        Box::pin(async { Ok(model) })
    }

    fn ask<'a>(&'a self, _: ModelId, _: Prompt<'a>) -> Later<'a, Result<Reply, Silence>> {
        Box::pin(async { Err(Silence::Free) })
    }
}

pub(crate) async fn offers(shared: &Shared) -> Result<Offers, Problem> {
    let offers = shared.models.all().await;
    offers.map(Offers).map_err(|_| Problem::server_error())
}

/// A choice of another agent is none of this one.
async fn is_of_agent(work: &mut Work, agent: AgentId, choice: ChoiceId) -> Result<(), Problem> {
    let there = records::agent(work, agent).await?;
    there.ok_or_else(Problem::not_found)?;
    let all = choices::all(work).await?;
    let counts = all.iter().any(|one| one.id == choice && one.agent == agent);
    counts.then_some(()).ok_or_else(Problem::models_changed)
}

/// Whoever reads the log later has to know which model did the work.
async fn note(
    work: &mut Work,
    owner: &Owner,
    agent: AgentId,
    (from, to): (ChoiceId, ChoiceId),
    now: OffsetDateTime,
) -> Result<(), Problem> {
    if from != to {
        let what = Noted::Models { from, to };
        gate::note(work, owner.member.into(), agent, what, now).await?;
    }
    Ok(())
}

async fn show(
    offers: &Offers,
    work: &mut Work,
    agent: AgentId,
    now: OffsetDateTime,
) -> Result<AgentModels, Problem> {
    let agent = records::agent(work, agent).await?;
    let agent = agent.ok_or_else(Problem::not_found)?;
    let used = choices::used_this_month(work, now).await?;
    let own = || used.iter().filter(|call| call.agent == agent.id);
    let chosen = choices::all(work).await?;
    Ok(AgentModels {
        cost: sum(own()),
        work: chosen
            .iter()
            .filter(|one| one.agent == agent.id)
            .map(|one| KindOfWork {
                choice: one.id.into(),
                kind: one.kind.clone(),
                personal_data: one.personal_data,
                model: one.model.into(),
                backup: one.backup.into(),
                cost: sum(used.iter().filter(|call| is_of(call, one))),
                options: options(&offers.0, &agent, one, &used),
                undo_until: one
                    .instead_of
                    .map(|_| one.chosen_at + choices::UNDO)
                    .filter(|until| *until > now),
            })
            .collect(),
    })
}

fn options(offers: &[Offer], agent: &Agent, chosen: &Chosen, used: &[Used]) -> Vec<ModelOption> {
    let calls = || used.iter().filter(|call| is_of(call, chosen));
    let tokens = calls().fold((0_i64, 0_i64), |(input, output), call| {
        (
            input.saturating_add(call.input_tokens),
            output.saturating_add(call.output_tokens),
        )
    });
    offers
        .iter()
        .filter(|one| one.writes)
        .map(|offer| (&offer.model, offer))
        .map(|(model, offer)| ModelOption {
            id: model.id.into(),
            name: offer.name.clone(),
            provider: offer.model.provider.name.clone(),
            hosted_in_eu: model.hosted_in_eu,
            refused: if chosen.personal_data && !model.may_see_personal_data() {
                Some(WhyNot::PersonalData)
            } else if model.price.currency == agent.monthly_limit.currency {
                None
            } else {
                Some(WhyNot::Currency)
            },
            cost: sum(calls().filter(|call| call.model == model.id)),
            would_cost: (tokens != (0, 0)).then(|| Spent {
                millionths: tokens
                    .0
                    .saturating_mul(model.price.input_cents)
                    .saturating_add(tokens.1.saturating_mul(model.price.output_cents)),
                currency: model.price.currency.to_string(),
            }),
        })
        .collect()
}

fn is_of(call: &Used, chosen: &Chosen) -> bool {
    call.agent == chosen.agent && call.kind == chosen.kind
}

pub(crate) fn sum<'a>(calls: impl IntoIterator<Item = &'a Used>) -> Vec<Spent> {
    let mut by_currency: BTreeMap<String, i64> = BTreeMap::new();
    for call in calls {
        let currency: Currency = call.currency;
        let so_far = by_currency.entry(currency.to_string()).or_default();
        *so_far = so_far.saturating_add(call.millionths);
    }
    by_currency
        .into_iter()
        .map(|(currency, millionths)| Spent {
            millionths,
            currency,
        })
        .collect()
}

fn one_model(offer: &Offer, chosen: &[Chosen], used: &[Used], quiet: Option<&Quiet>) -> OneModel {
    let id = offer.model.id;
    let does = || chosen.iter().filter(|one| one.model == id);
    let kinds: BTreeSet<&str> = does().map(|one| one.kind.as_str()).collect();
    let agents: BTreeSet<Uuid> = does().map(|one| one.agent.into()).collect();
    OneModel {
        id: id.into(),
        name: offer.name.clone(),
        provider: offer.model.provider.name.clone(),
        hosted_in_eu: offer.model.hosted_in_eu,
        writes: offer.writes,
        used_for: kinds.into_iter().map(str::to_owned).collect(),
        is_backup: chosen.iter().any(|one| one.backup == id),
        agents: agents.len(),
        cost: sum(used.iter().filter(|call| call.model == id)),
        quiet_since: quiet.map(|one| one.since),
    }
}

/// The providers by name, each with those of its models that do work or are a backup.
pub(crate) fn by_provider<'a>(
    offers: &'a [Offer],
    chosen: &[Chosen],
) -> Vec<(&'a str, Vec<ModelId>)> {
    let mut by_name: BTreeMap<&str, Vec<ModelId>> = BTreeMap::new();
    for offer in offers {
        let id = offer.model.id;
        let models = by_name.entry(&offer.model.provider.name).or_default();
        if chosen.iter().any(|one| one.model == id || one.backup == id) {
            models.push(id);
        }
    }
    by_name.into_iter().collect()
}

/// Models that nobody works with any more are no news, however they ended.
fn one_provider(
    name: &str,
    in_use: &[ModelId],
    quiet: Option<&Quiet>,
    (offers, chosen, used): (&[Offer], &[Chosen], &[Used]),
) -> OneProvider {
    let has = |id: ModelId| {
        let mut own = offers.iter().filter(|one| one.model.provider.name == name);
        own.any(|one| one.model.id == id)
    };
    // Whoever has another model by now does not work with a backup because of this.
    let still = |agent: &&AgentId| {
        let mut own = chosen.iter().filter(|one| one.agent == **agent);
        own.any(|one| in_use.contains(&one.model))
    };
    OneProvider {
        name: name.to_owned(),
        in_use: in_use.len(),
        cost: sum(used.iter().filter(|call| has(call.model))),
        quiet_since: quiet.map(|one| one.since),
        on_backup: quiet.map_or(0, |one| one.agents.iter().filter(still).count()),
    }
}
