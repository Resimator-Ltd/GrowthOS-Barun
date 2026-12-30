//! Raising the monthly limit of a model provider. The agent whose step did not fit asks for it, and
//! `connect`, which keeps the limit, does it. Neither knows the other, so what they share is here.

use growthos_domain::gate::{Act, MoneyAct};
use growthos_domain::{BudgetId, Currency, Money, ProviderId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Action, currency};

/// Raises the monthly limit of a provider. Only the owner's yes makes this happen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RaiseProviderLimit {
    provider: Uuid,
    /// The limit that the owner was told about. If it is another one by now, nothing happens.
    from_cents: i64,
    to_cents: i64,
    #[serde(with = "currency")]
    currency: Currency,
}

impl RaiseProviderLimit {
    /// From one amount to another, in the same currency.
    #[must_use]
    pub fn new(provider: ProviderId, from: Money, to_cents: i64) -> Self {
        Self {
            provider: provider.into(),
            from_cents: from.cents,
            to_cents,
            currency: from.currency,
        }
    }

    #[must_use]
    pub fn provider(&self) -> ProviderId {
        self.provider.into()
    }

    #[must_use]
    pub const fn from_cents(&self) -> i64 {
        self.from_cents
    }

    #[must_use]
    pub const fn to_cents(&self) -> i64 {
        self.to_cents
    }

    #[must_use]
    pub const fn currency(&self) -> Currency {
        self.currency
    }
}

impl Action for RaiseProviderLimit {
    const KIND: &'static str = "provider.raise_limit";
    const REVERSIBLE: bool = true;

    fn act(&self) -> Act {
        // The limit of a provider is a budget of its own.
        Act::Money(MoneyAct::RaiseBudget {
            budget: BudgetId::from(self.provider),
        })
    }

    fn cost(&self) -> Money {
        Money {
            cents: self.to_cents - self.from_cents,
            currency: self.currency,
        }
    }
}
