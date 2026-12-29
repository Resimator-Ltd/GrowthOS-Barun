//! What an agent may spend on models in a month (R-26). At the limit it stands still and asks the owner
//! for more, through the gate like anything about money.

use growthos_domain::gate::{Act, MoneyAct};
use growthos_domain::{ActionId, AgentId, BudgetId, Currency, Money, WorkspaceId};
use growthos_gate::{
    self as gate, Action, Approved, Deadline, Decided, Filter, NewQuestion, NoAnswer, Outcome,
    Proposer, Reversal,
};
use growthos_store::events::{self, Event};
use growthos_store::{Error, Store, Work};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::records;

/// How many of the parts in which calls are counted make a cent.
pub(crate) const PARTS: i64 = 1_000_000;

/// After this nobody waits for a call any more. If its end was not saved, nobody saw it.
pub(crate) const LONGEST_CALL: Duration = Duration::minutes(10);

/// A new limit is a multiple of this, so that it is easy to read.
const ROUND_CENTS: i64 = 500;

/// Changes the monthly limit of an agent. Only the owner's yes makes this happen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaiseLimit {
    agent: Uuid,
    /// The limit that the owner was told about. If it is another one by now, nothing happens.
    from_cents: i64,
    to_cents: i64,
    #[serde(with = "currency")]
    currency: Currency,
}

impl Action for RaiseLimit {
    const KIND: &'static str = "agent.raise_limit";
    const REVERSIBLE: bool = true;

    fn act(&self) -> Act {
        // The limit of an agent is a budget of its own.
        Act::Money(MoneyAct::RaiseBudget {
            budget: BudgetId::from(self.agent),
        })
    }

    fn cost(&self) -> Money {
        Money {
            cents: self.to_cents - self.from_cents,
            currency: self.currency,
        }
    }
}

mod currency {
    use growthos_domain::Currency;
    use serde::de::Error;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(currency: &Currency, to: S) -> Result<S::Ok, S::Error> {
        to.collect_str(currency)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Currency, D::Error> {
        let code = String::deserialize(from)?;
        Currency::parse(&code).ok_or_else(|| D::Error::custom("this is no currency"))
    }
}

/// Raises the limit as the owner approved it. Says whether it did: not when the limit was changed
/// meanwhile.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn raise(
    store: &Store,
    workspace: WorkspaceId,
    approved: Approved<RaiseLimit>,
) -> Result<bool, Error> {
    let raise = approved.into_action();
    let change = "update app.agents set monthly_limit_cents = $3
                   where id = $1 and monthly_limit_cents = $2 and currency = $4";
    set(store, workspace, &raise, change).await
}

/// Takes that back: the limit is lower again by as much as it was raised, also when another yes raised it
/// further meanwhile. What was spent stays spent.
///
/// # Errors
///
/// As [`raise`].
pub async fn take_back(
    store: &Store,
    workspace: WorkspaceId,
    approved: Approved<Reversal<RaiseLimit>>,
) -> Result<bool, Error> {
    let Reversal(raise) = approved.into_action();
    let change = "update app.agents
                     set monthly_limit_cents = greatest(monthly_limit_cents - ($3 - $2), 0)
                   where id = $1 and currency = $4";
    set(store, workspace, &raise, change).await
}

async fn set(
    store: &Store,
    workspace: WorkspaceId,
    raise: &RaiseLimit,
    change: &'static str,
) -> Result<bool, Error> {
    let mut work = store.begin(workspace).await?;
    let set = sqlx::query(change)
        .bind(raise.agent)
        .bind(raise.from_cents)
        .bind(raise.to_cents)
        .bind(raise.currency.to_string())
        .execute(work.connection())
        .await?;
    let is_set = set.rows_affected() == 1;
    if is_set {
        events::tell(&mut work, Event::AgentState(raise.agent.into())).await?;
    }
    work.commit().await?;
    Ok(is_set)
}

/// What an agent asked the owner when it reached its limit, as long as it stands still for that: until
/// the month is over in Helsinki, or the limit is higher.
///
/// # Errors
///
/// The database cannot answer.
pub async fn reached(
    work: &mut Work,
    agent: AgentId,
    now: OffsetDateTime,
) -> Result<Option<ActionId>, Error> {
    let asked: Option<Uuid> = sqlx::query_scalar(
        "select limit_action_id from app.agents
          where id = $1 and limit_reached_cents >= monthly_limit_cents
            and limit_reached_at >= date_trunc('month', $2 at time zone 'Europe/Helsinki')
                                    at time zone 'Europe/Helsinki'",
    )
    .bind(Uuid::from(agent))
    .bind(now)
    .fetch_optional(work.connection())
    .await?;
    Ok(asked.map(ActionId::from))
}

/// How an agent stands to its monthly limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Standing {
    /// It may go on, or at least try.
    Free,
    /// It asked the owner, and that is not over.
    Waits,
    /// The owner said no, or did not answer in time.
    Kept,
}

/// Whether an agent stands still at its limit. When the owner said yes and the limit was not raised all
/// the same, for example because the worker stopped in that moment, it does not: it asks again.
pub(crate) async fn standing(
    work: &mut Work,
    agent: AgentId,
    now: OffsetDateTime,
) -> Result<Standing, gate::Error> {
    let Some(asked) = reached(work, agent, now).await? else {
        return Ok(Standing::Free);
    };
    if gate::end_of(work, asked, now).await?.is_none() {
        return Ok(Standing::Waits);
    }
    Ok(if gate::is_refused(work, asked).await? {
        Standing::Kept
    } else {
        Standing::Free
    })
}

/// Whether a call fits into the monthly limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Room {
    Enough,
    /// Only when the calls that go on now cost less than they could. That is known soon.
    MaybeSoon,
    /// No, and the owner was asked.
    None,
}

/// Holds an agent until `work` ends, so that two calls cannot both take what is left. Says whether
/// `parts` more, in millionths of a cent, stay inside its limit. If not, it asks the owner, once for
/// each limit and month, and stands still.
///
/// A call counts for the month in which it began.
pub(crate) async fn has_room(
    work: &mut Work,
    agent: AgentId,
    parts: i64,
    now: OffsetDateTime,
) -> Result<Room, gate::Error> {
    let who = records::agent(work, agent)
        .await?
        .ok_or(gate::Error::Unknown)?;
    gate::may_begin(work, who.team).await?;
    let (limit_cents, asked_before): (i64, Option<Uuid>) = sqlx::query_as(
        "select monthly_limit_cents, limit_action_id from app.agents where id = $1 for update",
    )
    .bind(Uuid::from(agent))
    .fetch_one(work.connection())
    .await
    .map_err(Error::from)?;
    if standing(work, agent, now).await? != Standing::Free {
        return Ok(Room::None);
    }
    let month = this_month(work, agent, now).await?;
    let limit = limit_cents.saturating_mul(PARTS);
    let needed = month.spent.saturating_add(parts);
    if needed.saturating_add(month.going_on) <= limit {
        return Ok(Room::Enough);
    }
    if needed <= limit {
        return Ok(Room::MaybeSoon);
    }
    // Each question has a key of its own, because the agent asks only when the one before is over.
    let key = format!(
        "limit:{}:{}:{limit_cents}:{}",
        Uuid::from(agent),
        month.name,
        asked_before.map_or_else(|| "first".to_owned(), |before| before.to_string())
    );
    let action = ask(work, &who, (limit_cents, needed), &month, &key, now).await?;
    sqlx::query(
        "update app.agents set limit_reached_at = $2, limit_reached_cents = $3, limit_action_id = $4
          where id = $1",
    )
    .bind(Uuid::from(agent))
    .bind(now)
    .bind(limit_cents)
    .bind(Uuid::from(action))
    .execute(work.connection())
    .await
    .map_err(Error::from)?;
    Ok(Room::None)
}

/// What an agent used in the month of `now`, in Helsinki.
struct Used {
    /// In millionths of a cent, with the most that calls can cost whose end nobody saw.
    spent: i64,
    /// The most that the calls can cost that go on now.
    going_on: i64,
    /// Such as "2026-12".
    name: String,
    /// When the next month begins, and in words, such as "1 January".
    over_at: OffsetDateTime,
    over: String,
}

async fn this_month(work: &mut Work, agent: AgentId, now: OffsetDateTime) -> Result<Used, Error> {
    let (spent, going_on, name, over_at, over) = sqlx::query_as(
        "select c.spent, c.going_on, to_char(m.begins, 'YYYY-MM'), m.ends at time zone 'Europe/Helsinki',
                to_char(m.ends, 'FMDD FMMonth')
           from (select date_trunc('month', $2 at time zone 'Europe/Helsinki') as begins,
                        date_trunc('month', $2 at time zone 'Europe/Helsinki')
                          + interval '1 month' as ends) m
          cross join lateral (
                select coalesce(sum(cost_millionths) filter (where not goes_on), 0)::bigint as spent,
                       coalesce(sum(cost_millionths) filter (where goes_on), 0)::bigint as going_on
                  from (select cost_millionths, state = 'asked' and at > $3 as goes_on
                          from app.model_calls
                         where agent_id = $1 and at >= m.begins at time zone 'Europe/Helsinki'
                           and at < m.ends at time zone 'Europe/Helsinki') calls) c",
    )
    .bind(Uuid::from(agent))
    .bind(now)
    .bind(now - LONGEST_CALL)
    .fetch_one(work.connection())
    .await?;
    Ok(Used {
        spent,
        going_on,
        name,
        over_at,
        over,
    })
}

/// Half as much again, and enough for the call that did not fit.
fn higher(limit_cents: i64, needed: i64) -> i64 {
    let more = limit_cents.saturating_add(limit_cents / 2);
    let enough = more.max(whole_cents(needed));
    up_to_a_multiple(enough, ROUND_CENTS)
}

/// In whole cents, never less than it is. So nothing that cost money looks free.
pub(crate) fn whole_cents(parts: i64) -> i64 {
    parts / PARTS + i64::from(parts % PARTS > 0)
}

const fn up_to_a_multiple(of: i64, step: i64) -> i64 {
    let over = of % step;
    if over == 0 {
        of
    } else {
        of.saturating_add(step - over)
    }
}

/// Such as "€4,750" or "€12.50" (R-25).
pub(crate) fn words(cents: i64, currency: Currency) -> String {
    let (whole, rest) = (cents / 100, cents % 100);
    let digits = whole.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    let rest = if rest == 0 {
        String::new()
    } else {
        format!(".{rest:02}")
    };
    if currency == Currency::EUR {
        format!("€{grouped}{rest}")
    } else {
        format!("{currency} {grouped}{rest}")
    }
}

async fn ask(
    work: &mut Work,
    who: &records::Agent,
    (limit_cents, needed): (i64, i64),
    month: &Used,
    key: &str,
    now: OffsetDateTime,
) -> Result<ActionId, gate::Error> {
    let currency = who.monthly_limit.currency;
    let action = RaiseLimit {
        agent: who.id.into(),
        from_cents: limit_cents,
        to_cents: higher(limit_cents, needed),
        currency,
    };
    let (name, over) = (&who.name, &month.over);
    let limit = words(limit_cents, currency);
    let higher = words(action.to_cents, currency);
    let used = words(whole_cents(month.spent), currency);
    let question = NewQuestion {
        question: &format!("Raise the monthly limit of {name} to {higher}?"),
        recommendation: &format!("Raise it to {higher}, or leave it until {over}."),
        why: &format!(
            "{name} has used {used} of {limit} for AI this month. The next step could pass the limit."
        ),
        cost: &format!(
            "Up to {} more a month.",
            words(action.cost().cents, currency)
        ),
        yes: "Raise the limit",
        no: &format!("Keep {limit}"),
        after_yes: Decided {
            short: &format!("Limit of {name} raised to {higher}"),
            text: &format!("{name} goes on with the work."),
        },
        after_no: Decided {
            short: &format!("Limit of {name} stays at {limit}"),
            text: &format!("{name} stops until {over}."),
        },
        no_answer: NoAnswer {
            text: &format!("the limit stays at {limit}, and {name} waits until {over}."),
            then: None,
        },
        deadline: Deadline::At(month.over_at),
        starts_at: None,
        filter: Some(Filter::Money),
        plan: &[],
        proof: &[],
        last_time: None,
        always: None,
    };
    let from = Proposer {
        agent: who.id,
        team: who.team,
        role: who.role.clone(),
        business: who.business,
        permission: who.permission,
    };
    match gate::propose(work, &from, &action, key, Some(&question), now).await? {
        Outcome::Approved(action) | Outcome::Asked(action, _) => Ok(action),
        // Everything was stopped a moment ago. Nothing of this is saved, and it asks when work goes on.
        Outcome::Refused(_) => Err(gate::Error::Stopped),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_limit_is_half_as_much_again_and_enough() {
        for (limit, needed, higher_) in [
            (5_000, 5_001 * PARTS, 7_500),
            (1_300, 1_301 * PARTS, 2_000),
            (0, 1, 500),
            (1_000, 9_999 * PARTS + 1, 10_000),
            (1, 2 * PARTS, 500),
        ] {
            assert_eq!(higher(limit, needed), higher_, "{limit}");
        }
    }

    #[test]
    fn r25_money_reads_as_in_the_design() {
        for (cents, read) in [
            (0, "€0"),
            (4, "€0.04"),
            (4_998, "€49.98"),
            (5_000, "€50"),
            (475_000, "€4,750"),
            (123_456_789, "€1,234,567.89"),
        ] {
            assert_eq!(words(cents, Currency::EUR), read);
        }
        let usd = Currency::parse("USD");
        assert_eq!(usd.map(|usd| words(5_000, usd)), Some("USD 50".to_owned()));
    }

    #[test]
    fn what_cost_a_little_does_not_look_free() {
        assert_eq!(whole_cents(0), 0);
        assert_eq!(whole_cents(1), 1);
        assert_eq!(whole_cents(PARTS), 1);
        assert_eq!(whole_cents(PARTS + 1), 2);
    }
}
