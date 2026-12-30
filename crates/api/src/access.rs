//! Costs and access: who provides the models, and what the AI costs.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet};

use axum::{Extension, Json};
use growthos_connect::models as providers;
use growthos_connect::providers::{
    Error as NotStored, Known, connect as connect_with, replace_key as replace_with,
};
use growthos_connect::vault::Secret;
use growthos_domain::models::{Offer, Provider};
use growthos_domain::{AgentId, Currency, ModelId, Money, ProviderId, WorkspaceId};
use growthos_gate as gate;
use growthos_runtime::choices::{self, Chosen, Used};
use growthos_runtime::costs::{self, Finished};
use growthos_runtime::limit::{self, OfProvider};
use growthos_runtime::records::{self, Agent};
use growthos_store::Work;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use time::OffsetDateTime;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::body::{Body, Id};
use crate::chart::CHIEF;
use crate::models::{Spent, by_provider, offers, sum};
use crate::problem::Problem;

/// The most that a limit can be, in whole cents. It is far above any bill, and every sum with it still fits.
const HIGHEST: i64 = 1_000_000_000;

/// Everything on the page. A month is one in Helsinki, as for the limits of the agents.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Access {
    /// By name.
    providers: Vec<ModelProvider>,
    /// Those that the owner can connect now, by name. One of them can be among the others too, without a key.
    can_connect: Vec<CanConnect>,
    /// What the AI cost this month. Each currency stands by itself, because nobody can add them.
    spent: Vec<AiSpent>,
    /// What one finished task cost this month. Null when none was finished.
    #[schema(required)]
    per_task: Option<Vec<Spent>>,
    /// The same for last month.
    #[schema(required)]
    per_task_before: Option<Vec<Spent>>,
}

/// What Growth OS knows of a provider that has no key yet. None of it can be chosen (F72).
#[derive(Serialize, ToSchema)]
pub(crate) struct CanConnect {
    name: String,
    hosted: Hosted,
    /// In which its limit is counted.
    currency: String,
}

/// Connects a provider with a key of the owner.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewProvider {
    name: String,
    /// It goes in once and is in no answer.
    #[serde(deserialize_with = "pasted")]
    #[schema(value_type = String, format = Password, write_only)]
    key: Secret,
    /// What it may cost in a month.
    limit_cents: i64,
}

/// Another key for a provider that is connected.
#[derive(Deserialize, ToSchema)]
pub(crate) struct NewKey {
    /// It goes in once and is in no answer.
    #[serde(deserialize_with = "pasted")]
    #[schema(value_type = String, format = Password, write_only)]
    key: Secret,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelProvider {
    #[schema(value_type = String)]
    id: Uuid,
    name: String,
    /// Whether it has a key. Without one it is never asked.
    connected: bool,
    /// When its key was saved. Null without one.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    key_saved_at: Option<OffsetDateTime>,
    hosted: Hosted,
    /// How many of its models do work or are a backup.
    in_use: usize,
    /// Of this month.
    cost: Vec<Spent>,
    /// When one of its models last answered. Null when none ever did.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    last_used_at: Option<OffsetDateTime>,
    /// How many agents have one of its models, also as a backup.
    agents: usize,
    /// In which its limit is counted.
    currency: String,
    /// What all agents together may spend on its models in a month. Null until the owner sets it.
    #[schema(required)]
    limit: Option<ProviderLimit>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderLimit {
    cents: i64,
    /// What counts against it this month, in millionths of a cent.
    millionths: i64,
    stands: Stands,
    /// The question to raise it that the owner can answer now.
    #[schema(value_type = Option<String>, required)]
    question: Option<Uuid>,
    /// How many agents have a backup from another provider that is not at its limit.
    with_backup: usize,
    /// How many agents have work for which there is no such backup.
    without_backup: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Stands {
    Below,
    /// From 80% on (R-26).
    Near,
    /// Its models are not asked, because the next step could pass the limit.
    Reached,
}

/// What the owner lets a provider cost in a month.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewLimit {
    /// In the currency of the provider.
    limit_cents: i64,
}

/// Where the models of a provider run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Hosted {
    InEu,
    OutsideEu,
    /// In the EU, and in Norway, Iceland, Liechtenstein or Switzerland too, which counts as in the EU (F24).
    EuAndEfta,
    /// Some here and some there.
    Both,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AiSpent {
    currency: String,
    /// In millionths of a cent.
    millionths: i64,
    /// What all agents together may spend in a month. Null when no agent has a limit in this currency.
    #[schema(required)]
    limit_cents: Option<i64>,
    /// They add up to all of it. One without agents and without costs is left out.
    groups: Vec<SpentBy>,
}

#[derive(Serialize, ToSchema)]
pub(crate) struct SpentBy {
    group: Group,
    /// How many of its agents have a limit in this currency, without those of a business that was dropped.
    /// None can be left, although it cost something.
    agents: usize,
    /// In millionths of a cent.
    millionths: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Group {
    Businesses,
    SharedTeams,
    /// With the auditors, whatever team they are in.
    Headquarters,
}

/// Who provides the models, and what the AI costs.
#[utoipa::path(get, path = "/access", responses((status = 200, body = Access)))]
pub(crate) async fn access(Extension(shared): Extension<Shared>) -> Result<Json<Access>, Problem> {
    page(&shared).await.map(Json)
}

/// Tries a key at its provider, and connects the provider when the key is right. This is the yes itself (F74). Nothing is
/// kept of a key that was not taken.
#[utoipa::path(post, path = "/access/providers", request_body = NewProvider, responses((status = 200, body = Access)))]
pub(crate) async fn connect(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Body(NewProvider {
        name,
        key,
        limit_cents,
    }): Body<NewProvider>,
) -> Result<Json<Access>, Problem> {
    if !is_limit(limit_cents) {
        return Err(Problem::unreadable());
    }
    let adapter = shared.connects.iter().find(|one| one.known().name == name);
    let adapter = adapter.ok_or_else(Problem::not_found)?;
    // Nothing of the database is held meanwhile, because this can take a while.
    adapter
        .try_key(&key)
        .await
        .map_err(Problem::key_not_taken)?;
    let known = adapter.known();
    let limit = Money {
        cents: limit_cents,
        currency: currency_known(known),
    };
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let who = (owner.member.into(), shared.clock.now());
    let made = connect_with(&mut work, &shared.vault, known, (&key, limit), who).await;
    made.map_err(not_stored)?
        .ok_or_else(Problem::provider_connected)?;
    // One that was known before had a limit too, and work can wait for it.
    limit::look_again(&mut work).await?;
    work.commit().await?;
    page(&shared).await.map(Json)
}

/// Tries another key at its provider, and puts it in the place of the old one when it is right. The old one is deleted.
/// One that was not taken leaves the old one as it is. This is the yes itself (F74).
#[utoipa::path(put, path = "/access/providers/{id}/key", params(("id" = String, Path)), request_body = NewKey, responses((status = 200, body = Access)))]
pub(crate) async fn replace_key(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(NewKey { key }): Body<NewKey>,
) -> Result<Json<Access>, Problem> {
    let id = ProviderId::from(id);
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let name = providers::connected_name(&mut work, id).await?;
    // Nothing of the database is held while the key is tried.
    drop(work);
    let mut all = shared.connects.iter();
    let adapter = all.find(|one| name.as_deref() == Some(one.known().name));
    let adapter = adapter.ok_or_else(Problem::not_found)?;
    adapter
        .try_key(&key)
        .await
        .map_err(Problem::key_not_taken)?;
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let who = (owner.member.into(), shared.clock.now());
    let replaced = replace_with(&mut work, &shared.vault, (id, adapter.known()), &key, who).await;
    if !replaced.map_err(not_stored)? {
        return Err(Problem::not_found());
    }
    work.commit().await?;
    page(&shared).await.map(Json)
}

/// The cause is in the log. It says nothing about a key.
fn not_stored(error: NotStored) -> Problem {
    tracing::error!(%error, "a key was not stored");
    Problem::server_error()
}

/// What is wrong with it is never said in detail, because that could repeat it.
fn pasted<'de, D: Deserializer<'de>>(from: D) -> Result<Secret, D::Error> {
    let typed = String::deserialize(from).map_err(|_| D::Error::custom("no key"))?;
    Secret::pasted(typed).ok_or_else(|| D::Error::custom("no key"))
}

/// A whole amount above 0, as the page asks for it.
fn is_limit(cents: i64) -> bool {
    (100..=HIGHEST).contains(&cents) && cents % 100 == 0
}

const fn hosted(known: Known) -> Hosted {
    if known.hosted_in_eu && known.also_in_efta {
        Hosted::EuAndEfta
    } else if known.hosted_in_eu {
        Hosted::InEu
    } else {
        Hosted::OutsideEu
    }
}

fn currency_known(known: Known) -> Currency {
    let first = known.models.first();
    first.map_or(Currency::EUR, |(_, price)| price.currency)
}

/// Sets what a provider may cost in a month, from the next call on. This is the yes itself (F74).
#[utoipa::path(put, path = "/access/providers/{id}/limit", params(("id" = String, Path)), request_body = NewLimit, responses((status = 200, body = Access)))]
pub(crate) async fn set_limit(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Id(id): Id,
    Body(NewLimit { limit_cents }): Body<NewLimit>,
) -> Result<Json<Access>, Problem> {
    if !is_limit(limit_cents) {
        return Err(Problem::unreadable());
    }
    let (id, now) = (ProviderId::from(id), shared.clock.now());
    let currency = currency_of(&offers(&shared).await?.0, id);
    let limit = Money {
        cents: limit_cents,
        currency,
    };
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    if !providers::set_limit(&mut work, owner.member.into(), id, limit, now).await? {
        return Err(Problem::not_found());
    }
    limit::look_again(&mut work).await?;
    work.commit().await?;
    page(&shared).await.map(Json)
}

/// The currency in which the models of a provider are paid. A model that is paid in another one than the limit is
/// not asked, because nobody could say when the limit is reached.
fn currency_of(offers: &[Offer], provider: ProviderId) -> Currency {
    let mut own = offers
        .iter()
        .filter(|one| one.writes && one.model.provider.id == provider)
        .map(|one| one.model.price.currency);
    let first = own.next().unwrap_or(Currency::EUR);
    if own.all(|one| one == first) {
        first
    } else {
        Currency::EUR
    }
}

async fn page(shared: &Shared) -> Result<Access, Problem> {
    let offers = offers(shared).await?.0;
    let now = shared.clock.now();
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let chosen = choices::all(&mut work).await?;
    let used = choices::used_this_month(&mut work, now).await?;
    let models: Vec<ModelId> = offers.iter().map(|one| one.model.id).collect();
    let answered: HashMap<_, _> = costs::last_answers(&mut work, &models)
        .await?
        .into_iter()
        .collect();
    let agents = records::agents(&mut work).await?;
    let dropped: HashSet<_> = records::businesses(&mut work)
        .await?
        .into_iter()
        .filter(|one| one.dropped)
        .map(|one| one.id)
        .collect();
    let here = |agent: &Agent| agent.business.is_none_or(|id| !dropped.contains(&id));
    let [this_month, last_month] = costs::finished_tasks(&mut work, now).await?;
    let with_key: HashMap<_, _> = providers::with_a_key(&mut work)
        .await?
        .into_iter()
        .collect();
    let mut stand = HashMap::new();
    for offer in &offers {
        let provider = &offer.model.provider;
        if let Entry::Vacant(place) = stand.entry(provider.id) {
            place.insert(stands(&mut work, provider, &used, now).await?);
        }
    }
    let known = || shared.connects.iter().map(|one| one.known());
    let mut providers: Vec<_> = by_provider(&offers, &chosen)
        .into_iter()
        .map(|(name, in_use)| {
            provider(
                name,
                in_use.len(),
                (&offers, &chosen, &used, &answered),
                (&stand, &with_key),
            )
        })
        .collect();
    for one in providers
        .iter_mut()
        .filter(|one| one.connected && one.hosted == Hosted::InEu)
    {
        if let Some(known) = known().find(|known| known.name == one.name && known.also_in_efta) {
            one.hosted = hosted(known);
        }
    }
    let has_key = |name: &str| {
        providers
            .iter()
            .any(|one| one.connected && one.name == name)
    };
    let mut can_connect: Vec<_> = known()
        .filter(|known| !has_key(known.name))
        .map(|known| CanConnect {
            name: known.name.to_owned(),
            hosted: hosted(known),
            currency: currency_known(known).to_string(),
        })
        .collect();
    can_connect.sort_by(|one, other| one.name.cmp(&other.name));
    Ok(Access {
        providers,
        can_connect,
        spent: spent(&agents, here, &used),
        per_task: each(&this_month),
        per_task_before: each(&last_month),
    })
}

/// How a provider stands to its limit, without the agents. Nothing when it has none.
async fn stands(
    work: &mut Work,
    provider: &Provider,
    used: &[Used],
    now: OffsetDateTime,
) -> Result<Option<ProviderLimit>, Problem> {
    let Some(limit) = provider.limit else {
        return Ok(None);
    };
    let counted = used
        .iter()
        .filter(|call| provider.counted.contains(&call.model));
    let millionths = counted
        .map(|call| call.millionths)
        .fold(0_i64, i64::saturating_add);
    let asked = limit::of_provider(work, provider, now).await?;
    let question = match asked {
        OfProvider::Asked(action) => gate::open_question(work, action, now).await?,
        OfProvider::Free | OfProvider::Kept => None,
    };
    // A percent of the limit in millionths of a cent.
    let percent = limit.cents.saturating_mul(10_000);
    Ok(Some(ProviderLimit {
        cents: limit.cents,
        millionths,
        stands: if asked != OfProvider::Free || millionths > percent.saturating_mul(100) {
            Stands::Reached
        } else if limit.cents > 0 && millionths >= percent.saturating_mul(80) {
            Stands::Near
        } else {
            Stands::Below
        },
        question: question.map(Uuid::from),
        with_backup: 0,
        without_backup: 0,
    }))
}

/// How many different agents these choices are about.
fn agents_of<'a>(chosen: impl Iterator<Item = &'a Chosen>) -> usize {
    chosen.map(|one| one.agent).collect::<HashSet<_>>().len()
}

fn provider(
    name: &str,
    in_use: usize,
    (offers, chosen, used, answered): (
        &[Offer],
        &[Chosen],
        &[Used],
        &HashMap<ModelId, OffsetDateTime>,
    ),
    (stand, with_key): (
        &HashMap<ProviderId, Option<ProviderLimit>>,
        &HashMap<ProviderId, OffsetDateTime>,
    ),
) -> ModelProvider {
    let own = || {
        let own = offers.iter().filter(|one| one.model.provider.name == name);
        own.map(|one| &one.model)
    };
    let id = own().map(|one| one.provider.id).next();
    let is_own = |id: ModelId| own().any(|one| one.id == id);
    let has_room = |id: ModelId| {
        let offer = offers.iter().find(|one| one.model.id == id);
        let limit = offer.and_then(|one| stand.get(&one.model.provider.id)?.as_ref());
        limit.is_none_or(|limit| limit.stands != Stands::Reached)
    };
    let does_work = || chosen.iter().filter(|one| is_own(one.model));
    let limit = id.and_then(|id| stand.get(&id)?.as_ref());
    ModelProvider {
        id: id.map_or(Uuid::nil(), Uuid::from),
        name: name.to_owned(),
        connected: id.is_some_and(|id| with_key.contains_key(&id)),
        key_saved_at: id.and_then(|id| with_key.get(&id).copied()),
        hosted: match (
            own().any(|one| one.hosted_in_eu),
            own().all(|one| one.hosted_in_eu),
        ) {
            (_, true) => Hosted::InEu,
            (false, _) => Hosted::OutsideEu,
            (true, false) => Hosted::Both,
        },
        in_use,
        cost: sum(used
            .iter()
            .filter(|call| own().any(|one| one.id == call.model))),
        last_used_at: own().filter_map(|one| answered.get(&one.id)).max().copied(),
        agents: agents_of(
            chosen
                .iter()
                .filter(|one| is_own(one.model) || is_own(one.backup)),
        ),
        currency: id
            .map_or(Currency::EUR, |id| currency_of(offers, id))
            .to_string(),
        limit: limit.map(|limit| ProviderLimit {
            with_backup: agents_of(
                does_work().filter(|one| !is_own(one.backup) && has_room(one.backup)),
            ),
            without_backup: agents_of(
                does_work().filter(|one| is_own(one.backup) || !has_room(one.backup)),
            ),
            question: limit.question,
            ..*limit
        }),
    }
}

/// Only agents that are still here count and add their limit. What the others cost this month stays.
fn spent(agents: &[Agent], here: impl Fn(&Agent) -> bool, used: &[Used]) -> Vec<AiSpent> {
    let chief = agents
        .iter()
        .find(|one| one.role == CHIEF && one.business.is_none() && !one.is_auditor());
    let lead = chief.map(|chief| chief.team);
    let group_of = |agent: &Agent| match agent.business {
        _ if agent.is_auditor() => Group::Headquarters,
        Some(_) => Group::Businesses,
        None if Some(agent.team) == lead => Group::Headquarters,
        None => Group::SharedTeams,
    };
    let groups: HashMap<AgentId, Group> = agents
        .iter()
        .map(|agent| (agent.id, group_of(agent)))
        .collect();
    let of = |calls: &[&Used]| {
        let parts = calls.iter().map(|call| call.millionths);
        parts.fold(0_i64, i64::saturating_add)
    };

    let mut limits: BTreeMap<String, i64> = BTreeMap::new();
    for agent in agents.iter().filter(|agent| here(agent)) {
        let limit = agent.monthly_limit;
        let sum = limits.entry(limit.currency.to_string()).or_default();
        *sum = sum.saturating_add(limit.cents);
    }
    let mut currencies: Vec<String> = limits.keys().cloned().collect();
    currencies.extend(used.iter().map(|call| call.currency.to_string()));
    currencies.sort();
    currencies.dedup();
    currencies
        .into_iter()
        .map(|currency| {
            let calls: Vec<&Used> = used
                .iter()
                .filter(|call| call.currency.to_string() == currency)
                .collect();
            let by = |group: Group| {
                let calls: Vec<&Used> = calls
                    .iter()
                    .filter(|call| groups.get(&call.agent) == Some(&group))
                    .copied()
                    .collect();
                SpentBy {
                    group,
                    agents: agents
                        .iter()
                        .filter(|one| here(one) && group_of(one) == group)
                        .filter(|one| one.monthly_limit.currency.to_string() == currency)
                        .count(),
                    millionths: of(&calls),
                }
            };
            AiSpent {
                millionths: of(&calls),
                limit_cents: limits.get(&currency).copied().filter(|limit| *limit > 0),
                groups: [Group::Businesses, Group::SharedTeams, Group::Headquarters]
                    .into_iter()
                    .map(by)
                    .filter(|one| one.agents > 0 || one.millionths > 0)
                    .collect(),
                currency,
            }
        })
        .collect()
}

/// What one of these tasks cost, rounded up, so that nothing that cost money looks free.
fn each(finished: &Finished) -> Option<Vec<Spent>> {
    if finished.tasks == 0 {
        return None;
    }
    let shares = finished.cost.iter().map(|(currency, millionths)| {
        let rest = i64::from(millionths % finished.tasks > 0);
        Spent {
            millionths: millionths / finished.tasks + rest,
            currency: currency.to_string(),
        }
    });
    Some(shares.collect())
}
