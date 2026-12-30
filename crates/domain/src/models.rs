//! What the model router knows of a model, and how it asks one. `connect` fulfils it, and the router
//! never sees who does.

use std::pin::Pin;

use crate::{Currency, ModelId, Money, ProviderId};

/// What a million tokens cost, in whole cents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    pub input_cents: i64,
    pub output_cents: i64,
    pub currency: Currency,
}

impl Price {
    /// What so many tokens cost, in millionths of a cent. It is exact.
    #[must_use]
    pub fn of(self, input_tokens: u32, output_tokens: u32) -> i64 {
        let cost = |tokens: u32, cents: i64| i64::from(tokens).saturating_mul(cents);
        cost(input_tokens, self.input_cents).saturating_add(cost(output_tokens, self.output_cents))
    }
}

/// Who runs a model, and what the owner lets it cost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Provider {
    pub id: ProviderId,
    pub name: String,
    /// The most that all agents together may spend on its models in a month. Nothing until the owner set
    /// one.
    pub limit: Option<Money>,
    /// Its models that are paid in the currency of the limit. What they cost counts against it.
    pub counted: Vec<ModelId>,
}

/// A model that writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Model {
    pub id: ModelId,
    pub provider: Provider,
    pub hosted_in_eu: bool,
    pub allowed_for_personal_data: bool,
    pub price: Price,
}

impl Model {
    /// Whether it may be given personal data (R-20).
    #[must_use]
    pub const fn may_see_personal_data(&self) -> bool {
        self.hosted_in_eu && self.allowed_for_personal_data
    }

    /// Whether anybody could say when the limit of its provider is reached. Not when it is paid in another
    /// currency.
    #[must_use]
    pub fn counts(&self) -> bool {
        let limit = self.provider.limit;
        limit.is_none_or(|limit| limit.currency == self.price.currency)
    }
}

/// A model as a provider offers it, with what the owner reads about it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub model: Model,
    pub name: String,
    /// A language model writes. A decision model only picks (R-21).
    pub writes: bool,
}

/// What a model is given.
///
/// It has no `Debug`, so that personal data does not get into a log.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Prompt<'a> {
    /// Ours. Nothing that somebody else wrote is in here.
    pub instructions: &'a str,
    /// What the work is about. Much of it was written by others.
    pub content: &'a str,
    /// It writes no more tokens than this.
    pub max_output: u32,
}

/// What a model answered, as the provider counts it.
///
/// It has no `Debug`, for the same reason.
#[derive(Clone, PartialEq, Eq)]
pub struct Reply {
    /// The words of a stranger.
    pub text: String,
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// No answer came.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Silence {
    /// It is certain that the provider did nothing, and takes nothing for it.
    Free,
    /// It may have worked on it, and may take money for that.
    Unsure,
    /// It does not want to do this, and would say so again. It may take money for that.
    Refused,
}

/// Nobody can say now which models there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Away;

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The models of one workspace.
pub trait Models: Send + Sync {
    /// Every model of every provider that is connected.
    fn all(&self) -> Later<'_, Result<Vec<Offer>, Away>>;

    /// Nothing when there is no such model, or when it does not write.
    fn about(&self, model: ModelId) -> Later<'_, Result<Option<Model>, Away>>;

    /// Asks once. Whoever calls this may stop waiting at any time.
    fn ask<'a>(&'a self, model: ModelId, prompt: Prompt<'a>) -> Later<'a, Result<Reply, Silence>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn price(input_cents: i64, output_cents: i64) -> Price {
        Price {
            input_cents,
            output_cents,
            currency: Currency::EUR,
        }
    }

    #[test]
    fn a_call_that_costs_less_than_a_cent_is_counted_exactly() {
        assert_eq!(price(40, 200).of(1_000, 300), 100_000);
        assert_eq!(price(40, 200).of(0, 0), 0);
        assert_eq!(price(i64::MAX, 1).of(2, 1), i64::MAX);
    }

    #[test]
    fn r20_personal_data_needs_both_the_eu_and_the_permission() {
        for (hosted_in_eu, allowed_for_personal_data, may) in [
            (true, true, true),
            (true, false, false),
            (false, true, false),
            (false, false, false),
        ] {
            let model = Model {
                id: uuid::Uuid::nil().into(),
                provider: Provider {
                    id: uuid::Uuid::nil().into(),
                    name: "One".to_owned(),
                    limit: None,
                    counted: Vec::new(),
                },
                hosted_in_eu,
                allowed_for_personal_data,
                price: price(1, 1),
            };
            assert_eq!(model.may_see_personal_data(), may);
        }
    }
}
