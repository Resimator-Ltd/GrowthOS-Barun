//! Mistral, by key. What it offers, with the dates, is in `docs/architecture/integrations.md`.
//!
//! Built from the documentation. Nobody has tried it with a real key yet (step 2.0).

use std::pin::Pin;

use growthos_domain::Currency;
use growthos_domain::models::{Price, Prompt, Reply, Silence};
use reqwest::StatusCode;
use serde_json::json;

use crate::fetch::NoAuthorities;
use crate::models::Provider;
use crate::providers::chat::Chat;
use crate::providers::{Connects, Known, NotTaken};
use crate::vault::Secret;

/// What it is called in Growth OS.
pub const NAME: &str = "Mistral";
/// The only address that Growth OS uses. The usual one promises no place at all (R-20, F24).
const ADDRESS: &str = "https://api.eu.mistral.ai/v1";
/// Read on 30 December 2026. In whole cents for a million tokens, with the 10% for this address and rounded up, so that a
/// cost is never shown too low: €0.1275 and €0.51, and €0.595 and €1.785.
const MODELS: &[(&str, Price)] = &[
    ("mistral-large-4-0", euros(66, 197)),
    ("mistral-small-2603", euros(15, 57)),
];
/// They refuse before a model begins: a request or a key that is wrong, no money, a limit, too many requests. Only what
/// the documentation names.
const FREE: &[StatusCode] = &[
    StatusCode::BAD_REQUEST,
    StatusCode::UNAUTHORIZED,
    StatusCode::PAYMENT_REQUIRED,
    StatusCode::FORBIDDEN,
    StatusCode::NOT_FOUND,
    StatusCode::UNPROCESSABLE_ENTITY,
    StatusCode::TOO_MANY_REQUESTS,
];

const fn euros(input_cents: i64, output_cents: i64) -> Price {
    Price {
        input_cents,
        output_cents,
        currency: Currency::EUR,
    }
}

/// How much a model thinks before it answers. What it thinks is paid for and takes room from its answer, and the
/// large one thinks as much as it can when it is told nothing.
fn effort(name: &str) -> Option<&'static str> {
    match name {
        "mistral-small-2603" => Some("none"),
        "mistral-large-4-0" => Some("low"),
        _ => None,
    }
}

pub struct Mistral(Chat);

impl Mistral {
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    pub fn new() -> Result<Self, NoAuthorities> {
        Chat::at(ADDRESS.to_owned()).map(Self)
    }

    /// Asks a server on this machine. For tests only.
    ///
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    #[cfg(feature = "testing")]
    pub fn for_test(address: &str) -> Result<Self, NoAuthorities> {
        Chat::at(format!("{address}/v1")).map(Self)
    }

    async fn once(&self, key: &Secret, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        let mut question = json!({
            "model": name,
            "messages": [
                { "role": "system", "content": prompt.instructions },
                { "role": "user", "content": prompt.content },
            ],
            "max_tokens": prompt.max_output,
            // Every agent answers in JSON.
            "response_format": { "type": "json_object" },
        });
        if let Some(effort) = effort(name) {
            question["reasoning_effort"] = effort.into();
        }
        self.0.ask(key, &question, (FREE, &[])).await
    }
}

impl Connects for Mistral {
    fn known(&self) -> Known {
        Known {
            name: NAME,
            hosted_in_eu: true,
            also_in_efta: true,
            models: MODELS,
        }
    }

    fn try_key<'a>(
        &'a self,
        key: &'a Secret,
    ) -> Pin<Box<dyn Future<Output = Result<(), NotTaken>> + Send + 'a>> {
        Box::pin(self.0.try_key(key))
    }
}

impl Provider for Mistral {
    fn ask<'a>(
        &'a self,
        key: &'a Secret,
        name: &'a str,
        prompt: Prompt<'a>,
    ) -> Pin<Box<dyn Future<Output = Result<Reply, Silence>> + Send + 'a>> {
        Box::pin(self.once(key, name, prompt))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_provider_mistral_thinks_only_as_much_as_we_say() {
        assert_eq!(effort("mistral-small-2603"), Some("none"));
        assert_eq!(effort("mistral-large-4-0"), Some("low"));
        assert_eq!(effort("another"), None);
    }

    /// R-20: the usual address promises no place.
    #[test]
    fn r20_the_provider_mistral_is_asked_in_the_eu_and_only_with_encryption() {
        let mistral = Mistral::new().ok().map(|one| one.0.address);
        assert_eq!(mistral.as_deref(), Some("https://api.eu.mistral.ai/v1"));
    }
}
