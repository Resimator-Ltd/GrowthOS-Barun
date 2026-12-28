//! What an action is, and how it is stored.

use std::fmt;

use growthos_domain::gate::{Act, MoneyAct};
use growthos_domain::{ActionId, Currency, Money};
use growthos_store::Work;
use serde::Serialize;
use serde::de::DeserializeOwned;
use sha2::{Digest, Sha256};
use sqlx::Row;
use sqlx::postgres::PgRow;
use uuid::Uuid;

use crate::Error;

/// Something that can be done in the world.
///
/// The type says what it is and what it costs, never the agent that proposes it. So an agent cannot
/// pass off a payment as something ordinary.
pub trait Action: Serialize + DeserializeOwned {
    /// What it is stored as, such as `calendar.add`. No two types share one.
    const KIND: &'static str;

    /// Whether it can be taken back after it ran. Then the service that does it must be able to do
    /// that too, or the program does not compile.
    const REVERSIBLE: bool;

    /// What it does, for the policy. An ordinary one names [`Action::KIND`].
    fn act(&self) -> Act;

    /// What running it costs. Zero when it is free.
    fn cost(&self) -> Money;
}

/// An action that is ready to be stored.
#[derive(Clone)]
pub struct Prepared {
    pub(crate) act: Act,
    pub(crate) cost: Money,
    pub(crate) facts: Facts,
}

/// Without the action itself, which may hold a secret (R-19).
impl fmt::Debug for Prepared {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Prepared")
            .field("kind", &self.facts.kind)
            .finish_non_exhaustive()
    }
}

impl Prepared {
    /// Writes an action down.
    ///
    /// # Errors
    ///
    /// The action contradicts itself, or cannot be written as JSON.
    pub fn new<A: Action>(action: &A) -> Result<Self, Error> {
        let act = action.act();
        let cost = action.cost();
        let class = match &act {
            Act::Money(_) => "money",
            Act::Publish => "publish",
            Act::Message => "message",
            Act::LiveTrade => "live_trade",
            Act::SignUpOrPay => "sign_up_or_pay",
            Act::AcceptTerms => "accept_terms",
            Act::SecretChange => "secret_change",
            Act::Destructive => "destructive",
            Act::Ordinary(kind) if kind != A::KIND => return Err(Error::KindDiffers),
            Act::Ordinary(_) => "other",
        };
        let (budget, moved_cents) = match &act {
            Act::Money(MoneyAct::MoveInside { budget, amount }) => {
                if amount.currency != cost.currency {
                    return Err(Error::MixedCurrencies);
                }
                (Some(Uuid::from(*budget)), Some(amount.cents))
            }
            Act::Money(MoneyAct::RaiseBudget { budget }) => (Some(Uuid::from(*budget)), None),
            _ => (None, None),
        };
        let facts = Facts {
            class: class.to_owned(),
            kind: A::KIND.to_owned(),
            payload: serde_json::to_string(action)?,
            budget,
            moved_cents,
            cost_cents: cost.cents,
            currency: cost.currency.to_string(),
            reversible: A::REVERSIBLE,
        };
        Ok(Self { act, cost, facts })
    }
}

/// An action as its row holds it.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Facts {
    pub class: String,
    pub kind: String,
    pub payload: String,
    pub budget: Option<Uuid>,
    pub moved_cents: Option<i64>,
    pub cost_cents: i64,
    pub currency: String,
    pub reversible: bool,
}

impl Facts {
    /// What the policy needs to know, read back from the row. Nothing when the row makes no sense.
    pub fn for_policy(&self) -> Option<(Act, Money)> {
        let currency = Currency::parse(&self.currency)?;
        let money = |cents| Money { cents, currency };
        let act = match (self.class.as_str(), self.budget, self.moved_cents) {
            ("money", Some(budget), Some(cents)) => Act::Money(MoneyAct::MoveInside {
                budget: budget.into(),
                amount: money(cents),
            }),
            ("money", Some(budget), None) => Act::Money(MoneyAct::RaiseBudget {
                budget: budget.into(),
            }),
            ("money", None, None) => Act::Money(MoneyAct::Pay),
            ("publish", ..) => Act::Publish,
            ("message", ..) => Act::Message,
            ("live_trade", ..) => Act::LiveTrade,
            ("sign_up_or_pay", ..) => Act::SignUpOrPay,
            ("accept_terms", ..) => Act::AcceptTerms,
            ("secret_change", ..) => Act::SecretChange,
            ("destructive", ..) => Act::Destructive,
            ("other", ..) => Act::Ordinary(self.kind.clone()),
            _ => return None,
        };
        Some((act, money(self.cost_cents)))
    }
}

/// Who proposed an action, as its row holds it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct From {
    pub agent: Uuid,
    pub team: Uuid,
    pub role: String,
    pub business: Option<Uuid>,
}

/// A stored action: everything that an approval of it is for.
#[derive(Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Stored {
    pub id: Uuid,
    pub from: From,
    pub facts: Facts,
}

impl Stored {
    /// Stores the action, unless one with this key exists. Says whether it did. A reversal names
    /// the action that it reverses and the approval that was taken back.
    pub async fn insert(
        &self,
        work: &mut Work,
        key: &str,
        state: &str,
        reverses: Option<(Uuid, Uuid)>,
    ) -> Result<bool, Error> {
        let Self { id, from, facts } = self;
        let added = sqlx::query(
            "insert into app.actions (id, agent_id, team_id, role, business_id, class, kind,
                                      payload, budget_id, moved_cents, cost_cents, currency,
                                      reversible, idempotency_key, state,
                                      reverses_action_id, reverses_approval_id)
             values ($1, $2, $3, $4, $5, $6, $7, $8::text::json, $9, $10, $11, $12, $13, $14, $15,
                     $16, $17)
             on conflict (workspace_id, idempotency_key) do nothing",
        )
        .bind(id)
        .bind(from.agent)
        .bind(from.team)
        .bind(&from.role)
        .bind(from.business)
        .bind(&facts.class)
        .bind(&facts.kind)
        .bind(&facts.payload)
        .bind(facts.budget)
        .bind(facts.moved_cents)
        .bind(facts.cost_cents)
        .bind(&facts.currency)
        .bind(facts.reversible)
        .bind(key)
        .bind(state)
        .bind(reverses.map(|(action, _)| action))
        .bind(reverses.map(|(_, approval)| approval))
        .execute(work.connection())
        .await?;
        Ok(added.rows_affected() == 1)
    }

    /// The columns that [`Stored::read`] needs, of `app.actions a`.
    pub const COLUMNS: &'static str = "a.id as action_id, a.agent_id, a.team_id, a.role,
        a.business_id, a.class, a.kind, a.payload::text as payload, a.budget_id, a.moved_cents,
        a.cost_cents, a.currency::text as currency, a.reversible";

    pub fn read(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("action_id")?,
            from: From {
                agent: row.try_get("agent_id")?,
                team: row.try_get("team_id")?,
                role: row.try_get("role")?,
                business: row.try_get("business_id")?,
            },
            facts: Facts {
                class: row.try_get("class")?,
                kind: row.try_get("kind")?,
                payload: row.try_get("payload")?,
                budget: row.try_get("budget_id")?,
                moved_cents: row.try_get("moved_cents")?,
                cost_cents: row.try_get("cost_cents")?,
                currency: row.try_get("currency")?,
                reversible: row.try_get("reversible")?,
            },
        })
    }

    pub fn action(&self) -> ActionId {
        self.id.into()
    }
}

/// Reads an action, and holds it until the work ends.
pub(crate) async fn stored(work: &mut Work, id: Uuid) -> Result<Stored, Error> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {} from app.actions a where a.id = $1 for update",
        Stored::COLUMNS
    )))
    .bind(id)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    Ok(Stored::read(&row)?)
}

/// The hash of everything in `shown`. Any other text, amount or receiver gives another one.
pub(crate) fn hash(shown: &impl Serialize) -> Result<Vec<u8>, Error> {
    Ok(Sha256::digest(serde_json::to_vec(shown)?).to_vec())
}
