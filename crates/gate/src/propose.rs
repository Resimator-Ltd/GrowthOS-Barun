//! What an agent wants to do, and what the gate decides about it.

use growthos_domain::gate::{
    Act, Decision, MoneyAct, MovedThisMonth, Permission, Policy, Proposal, RuleInUse, Scope,
    StandingRule, decide,
};
use growthos_domain::{ActionId, AgentId, BudgetId, BusinessId, Currency, MemberId, Money};
use growthos_domain::{QuestionId, RuleId, TeamId};
use growthos_store::{Work, jobs};
use serde_json::json;
use sqlx::Row;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::action::{Action, From, Prepared, Stored, hash};
use crate::log::{self, Actor};
use crate::question::{self, AlwaysFor, NewQuestion, rule_for};
use crate::rules::scope;
use crate::{Error, RUN, stop};

/// How long the owner can take an answer back (R-08).
pub(crate) const UNDO: Duration = Duration::minutes(10);
/// How long a yes lasts if the action has not run (F13).
const VALID: Duration = Duration::hours(24);
/// No month is longer, not even one with an extra hour when summer time ends. Counting back this
/// far keeps the promise in every calendar month, whatever the time zone, at the price of asking a
/// little sooner than needed.
const MONTH: Duration = Duration::days(32);

/// The agent that proposes, as the runtime knows it.
#[derive(Clone, Debug)]
pub struct Proposer {
    pub agent: AgentId,
    pub team: TeamId,
    pub role: String,
    /// Nothing for an agent that all businesses share.
    pub business: Option<BusinessId>,
    pub permission: Permission,
}

impl Proposer {
    /// Whoever proposed a stored action, with what the agent may do now.
    pub(crate) fn of(action: &Stored, permission: Permission) -> Self {
        let from = &action.from;
        Self {
            agent: from.agent.into(),
            team: from.team.into(),
            role: from.role.clone(),
            business: from.business.map(BusinessId::from),
            permission,
        }
    }
}

/// What became of an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It may run. [`crate::start`] gives it.
    Approved(ActionId),
    /// It waits for the owner.
    Asked(ActionId, QuestionId),
    /// It does not run.
    Refused(ActionId),
}

/// Who said yes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Yes {
    Owner(MemberId),
    /// The owner took an answer back, which is the yes to reversing what was done.
    Undo(MemberId),
    Rule(RuleId),
    Permission,
}

/// Decides about an action, and stores it with the decision. When the owner must be asked, the
/// question is stored too.
///
/// The same `key` proposes the same action only once: a second time nothing is added, and the
/// outcome is what became of the first.
///
/// # Errors
///
/// The owner must be asked and `question` is missing or not complete, or the action or the question
/// contradicts itself. Then the caller must drop `work` without saving it.
pub async fn propose<A: Action>(
    work: &mut Work,
    proposer: &Proposer,
    action: &A,
    key: &str,
    question: Option<&NewQuestion<'_>>,
    now: OffsetDateTime,
) -> Result<Outcome, Error> {
    let prepared = Prepared::new(action)?;
    stop::hold_one(work).await?;
    let from = From {
        agent: proposer.agent.into(),
        team: proposer.team.into(),
        role: proposer.role.clone(),
        business: proposer.business.map(Uuid::from),
    };
    let stored = Stored {
        id: Uuid::now_v7(),
        from: from.clone(),
        facts: prepared.facts.clone(),
    };
    if !stored.insert(work, key, "waiting", None).await? {
        return existing(work, &stored, key).await;
    }
    let agent = Actor::Agent(from.agent);
    log::write(
        work,
        now,
        agent,
        "proposed",
        stored.id,
        &json!({ "kind": A::KIND }),
    )
    .await?;

    let rules = rules(work, proposer).await?;
    let decision = decision(work, proposer, &prepared.act, prepared.cost, &rules, now).await?;
    log_decision(work, &stored, decision, now).await?;
    match decision {
        Decision::Run { rule } => {
            let yes = rule.map_or(Yes::Permission, Yes::Rule);
            approve(work, &stored, yes, &hash(&stored)?, None, now).await?;
            Ok(Outcome::Approved(stored.action()))
        }
        Decision::Refuse(_) => {
            sqlx::query("update app.actions set state = 'refused' where id = $1")
                .bind(stored.id)
                .execute(work.connection())
                .await?;
            Ok(Outcome::Refused(stored.action()))
        }
        Decision::Ask => {
            let question = question.ok_or(Error::NoQuestion)?;
            if let Some(always) = question.always {
                // Only for repeats, so the owner reads what was decided the last time (R-05).
                if question.last_time.is_none_or(|text| text.trim().is_empty()) {
                    return Err(Error::NeverARule);
                }
                let scope = match always.scope {
                    AlwaysFor::Agent => Scope::Agent(proposer.agent),
                    AlwaysFor::Business => {
                        Scope::Business(proposer.business.ok_or(Error::NeverARule)?)
                    }
                    AlwaysFor::Role => Scope::Role(proposer.role.clone()),
                };
                rule_for(&prepared, scope, always.moves).map_err(|_| Error::NeverARule)?;
            }
            let then = match &question.no_answer.then {
                Some(then) => Some(no_answer(work, proposer, then, from, key, now).await?),
                None => None,
            };
            let id = question::ask(work, &stored, question, then.as_ref(), now).await?;
            Ok(Outcome::Asked(stored.action(), id))
        }
    }
}

async fn log_decision(
    work: &mut Work,
    action: &Stored,
    decision: Decision,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let detail = match decision {
        Decision::Run { rule } => json!({ "decision": "run", "rule": rule.map(Uuid::from) }),
        Decision::Ask => json!({ "decision": "ask" }),
        Decision::Refuse(_) => json!({ "decision": "refuse" }),
    };
    log::write(work, now, Actor::System, "decided", action.id, &detail).await
}

/// Decides again about a stored action, and approves it if it may run without the owner. Says
/// whether it may.
pub(crate) async fn settle(
    work: &mut Work,
    proposer: &Proposer,
    action: &Stored,
    rules: &[RuleInUse],
    now: OffsetDateTime,
) -> Result<bool, Error> {
    let Some((act, cost)) = action.facts.for_policy() else {
        return Ok(false);
    };
    let decision = decision(work, proposer, &act, cost, rules, now).await?;
    log_decision(work, action, decision, now).await?;
    let Decision::Run { rule } = decision else {
        return Ok(false);
    };
    let yes = rule.map_or(Yes::Permission, Yes::Rule);
    approve(work, action, yes, &hash(action)?, None, now).await?;
    Ok(true)
}

/// Stores what happens with no answer. It may only be something that the agent's permission level
/// allows by itself, so that silence is never a yes.
async fn no_answer(
    work: &mut Work,
    proposer: &Proposer,
    then: &Prepared,
    from: From,
    key: &str,
    now: OffsetDateTime,
) -> Result<Stored, Error> {
    // Without the rules. One may be taken back before the deadline.
    if decision(work, proposer, &then.act, then.cost, &[], now).await?
        != (Decision::Run { rule: None })
    {
        return Err(Error::DefaultNeedsYes);
    }
    let stored = Stored {
        id: Uuid::now_v7(),
        from,
        facts: then.facts.clone(),
    };
    if !stored
        .insert(work, &format!("{key} with no answer"), "proposed", None)
        .await?
    {
        return Err(Error::KeyReused);
    }
    Ok(stored)
}

/// What became of the action that was proposed with this key before.
async fn existing(work: &mut Work, again: &Stored, key: &str) -> Result<Outcome, Error> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {}, a.state, q.id as question_id, q.state as question_state
           from app.actions a left join app.questions q on q.action_id = a.id
                and q.replaced_at is null
          where a.idempotency_key = $1",
        Stored::COLUMNS
    )))
    .bind(key)
    .fetch_one(work.connection())
    .await?;
    let first = Stored::read(&row)?;
    if first.from != again.from || first.facts != again.facts {
        return Err(Error::KeyReused);
    }
    let state: &str = row.try_get("state")?;
    let question: Option<Uuid> = row.try_get("question_id")?;
    Ok(match (state, question) {
        ("waiting", Some(question)) => Outcome::Asked(first.action(), question.into()),
        ("refused", _) => Outcome::Refused(first.action()),
        ("proposed" | "waiting", _) => return Err(Error::KeyReused),
        _ => Outcome::Approved(first.action()),
    })
}

/// Asks the policy.
async fn decision(
    work: &mut Work,
    proposer: &Proposer,
    act: &Act,
    cost: Money,
    rules: &[RuleInUse],
    now: OffsetDateTime,
) -> Result<Decision, Error> {
    let moved_this_month = match act {
        Act::Money(MoneyAct::MoveInside { budget, amount }) => {
            moved(work, *budget, amount.currency, now).await?
        }
        _ => None,
    };
    let policy = Policy {
        permission: proposer.permission,
        stopped: stop::is_stopped(work, proposer.team.into()).await?,
        rules,
        moved_this_month,
    };
    let proposal = Proposal {
        agent: proposer.agent,
        role: proposer.role.clone(),
        business: proposer.business,
        act: act.clone(),
        cost,
    };
    Ok(decide(&policy, &proposal))
}

/// What rules let through in a budget this month, whoever moved it, and what is still to run.
/// Nothing when it cannot be added up.
async fn moved(
    work: &mut Work,
    budget: BudgetId,
    currency: Currency,
    now: OffsetDateTime,
) -> Result<Option<MovedThisMonth>, Error> {
    // One at a time for each budget. Two at once would each not see what the other moves.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(Uuid::from(budget).to_string())
        .execute(work.connection())
        .await?;
    let (cents, mixed): (i64, bool) = sqlx::query_as(
        "select coalesce(sum(a.moved_cents), 0)::bigint, coalesce(bool_or(a.currency <> $2), false)
           from app.approvals p join app.actions a on a.id = p.action_id
          where p.given_by = 'rule' and p.taken_back_at is null and a.budget_id = $1
            and (a.state in ('approved', 'running') or a.ran_at > $3)",
    )
    .bind(Uuid::from(budget))
    .bind(currency.to_string())
    .bind(now - MONTH)
    .fetch_one(work.connection())
    .await?;
    Ok((!mixed).then_some(MovedThisMonth {
        budget,
        amount: Money { cents, currency },
    }))
}

/// The "Always do this" of the owner that count for this agent, without those taken back.
pub(crate) async fn rules(work: &mut Work, proposer: &Proposer) -> Result<Vec<RuleInUse>, Error> {
    let rows = sqlx::query(
        "select id, scope, agent_id, business_id, role, kind, budget_id, up_to_cents,
                currency::text as currency
           from app.standing_rules
          where revoked_at is null and (agent_id = $1 or business_id = $2 or role = $3)
          order by id",
    )
    .bind(Uuid::from(proposer.agent))
    .bind(proposer.business.map(Uuid::from))
    .bind(&proposer.role)
    .fetch_all(work.connection())
    .await?;
    let mut rules = Vec::with_capacity(rows.len());
    for row in rows {
        let scope = scope(&row)?;
        let (act, up_to) = match row.try_get::<Option<Uuid>, _>("budget_id")? {
            Some(budget) => {
                let currency: &str = row.try_get("currency")?;
                let up_to = Money {
                    cents: row.try_get("up_to_cents")?,
                    currency: Currency::parse(currency).ok_or(Error::NeverARule)?,
                };
                let act = Act::Money(MoneyAct::MoveInside {
                    budget: budget.into(),
                    amount: up_to,
                });
                (act, Some(up_to))
            }
            None => (Act::Ordinary(row.try_get("kind")?), None),
        };
        rules.push(RuleInUse {
            id: row.try_get::<Uuid, _>("id")?.into(),
            rule: StandingRule::new(scope, &act, up_to).map_err(|_| Error::NeverARule)?,
        });
    }
    Ok(rules)
}

/// Stores a yes, for exactly what `hash` was made from.
pub(crate) async fn approve(
    work: &mut Work,
    action: &Stored,
    yes: Yes,
    hash: &[u8],
    starts_at: Option<OffsetDateTime>,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let start = starts_at.unwrap_or(now).max(now);
    let (by, member, rule, actor) = match yes {
        Yes::Owner(member) => {
            let member = Uuid::from(member);
            ("owner", Some(member), None, Actor::Owner(member))
        }
        Yes::Undo(member) => {
            let member = Uuid::from(member);
            ("owner", Some(member), None, Actor::Owner(member))
        }
        Yes::Rule(rule) => ("rule", None, Some(Uuid::from(rule)), Actor::System),
        Yes::Permission => ("permission", None, None, Actor::System),
    };
    // What an "Always do this" lets through waits as long as the answer that made the rule can be
    // undone.
    let start = match yes {
        Yes::Rule(rule) => {
            let made_at: OffsetDateTime =
                sqlx::query_scalar("select made_at from app.standing_rules where id = $1")
                    .bind(Uuid::from(rule))
                    .fetch_one(work.connection())
                    .await?;
            start.max(made_at + UNDO)
        }
        _ => start,
    };
    // The owner can take an answer back for a while, so what cannot be taken back waits (F12).
    let run_after = if matches!(yes, Yes::Owner(_)) && !action.facts.reversible {
        start.max(now + UNDO)
    } else {
        start
    };
    let id = Uuid::now_v7();
    let valid_until = start.checked_add(VALID).ok_or(Error::TooLate)?;
    sqlx::query(
        "insert into app.approvals (id, action_id, given_by, member_id, standing_rule_id,
                                    payload_hash, approved_at, valid_until)
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(action.id)
    .bind(by)
    .bind(member)
    .bind(rule)
    .bind(hash)
    .bind(now)
    .bind(valid_until)
    .execute(work.connection())
    .await?;
    sqlx::query("update app.actions set state = 'approved', run_after = $2 where id = $1")
        .bind(action.id)
        .bind(run_after)
        .execute(work.connection())
        .await?;
    jobs::add(work, RUN, &format!("run {id}"), action.id, run_after).await?;
    log::write(
        work,
        now,
        actor,
        "approved",
        action.id,
        &json!({ "by": by, "rule": rule }),
    )
    .await
}
