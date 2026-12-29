//! Costs and access: who provides the models, and what the AI costs.

use std::collections::{BTreeMap, HashMap, HashSet};

use axum::{Extension, Json};
use growthos_domain::models::Offer;
use growthos_domain::{AgentId, ModelId, WorkspaceId};
use growthos_runtime::choices::{self, Used};
use growthos_runtime::costs::{self, Finished};
use growthos_runtime::records::{self, Agent};
use serde::Serialize;
use time::OffsetDateTime;
use utoipa::ToSchema;

use crate::Shared;
use crate::chart::CHIEF;
use crate::models::{Spent, by_provider, offers, sum};
use crate::problem::Problem;

/// Everything on the page. A month is one in Helsinki, as for the limits of the agents.
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Access {
    /// By name.
    providers: Vec<ModelProvider>,
    /// What the AI cost this month. Each currency stands by itself, because nobody can add them.
    spent: Vec<AiSpent>,
    /// What one finished task cost this month. Null when none was finished.
    #[schema(required)]
    per_task: Option<Vec<Spent>>,
    /// The same for last month.
    #[schema(required)]
    per_task_before: Option<Vec<Spent>>,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ModelProvider {
    name: String,
    hosted: Hosted,
    /// How many of its models do work or are a backup.
    in_use: usize,
    /// Of this month.
    cost: Vec<Spent>,
    /// When one of its models last answered. Null when none ever did.
    #[serde(with = "time::serde::rfc3339::option")]
    #[schema(value_type = Option<String>, format = DateTime, required)]
    last_used_at: Option<OffsetDateTime>,
}

/// Where the models of a provider run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Hosted {
    InEu,
    OutsideEu,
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
    let offers = offers(&shared).await?.0;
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
    let providers = by_provider(&offers, &chosen);
    Ok(Json(Access {
        providers: providers
            .into_iter()
            .map(|(name, in_use)| provider(name, in_use.len(), &offers, &used, &answered))
            .collect(),
        spent: spent(&agents, here, &used),
        per_task: each(&this_month),
        per_task_before: each(&last_month),
    }))
}

fn provider(
    name: &str,
    in_use: usize,
    offers: &[Offer],
    used: &[Used],
    answered: &HashMap<ModelId, OffsetDateTime>,
) -> ModelProvider {
    let own = || {
        let own = offers.iter().filter(|one| one.provider == name);
        own.map(|one| &one.model)
    };
    ModelProvider {
        name: name.to_owned(),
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
