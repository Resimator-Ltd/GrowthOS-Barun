//! `OpenAI`, by key. What it offers, with the dates, is in `docs/architecture/integrations.md`.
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
pub const NAME: &str = "OpenAI";
/// The usual address. It promises no place, so personal data never goes there (R-20).
const ADDRESS: &str = "https://api.openai.com/v1";
/// Read on 30 December 2026: $2 and $10, and $0.10 and $0.50. The agents have limits in euros, so a dollar counts as
/// €0.95. The European Central Bank had it at €0.9437 on that day. In whole cents for a million tokens, rounded up.
const MODELS: &[(&str, Price)] = &[
    ("gpt-6.2-sol", euros(190, 950)),
    ("gpt-6-luna", euros(10, 48)),
];
/// They refuse before a model begins: a wrong key, no such model, too many requests, no money.
const FREE: &[StatusCode] = &[
    StatusCode::UNAUTHORIZED,
    StatusCode::NOT_FOUND,
    StatusCode::TOO_MANY_REQUESTS,
];
/// A check of what was asked can say these, and `OpenAI` wants nobody to ask the same again. The documentation does not say that
/// they are free.
const REFUSED: &[StatusCode] = &[StatusCode::BAD_REQUEST, StatusCode::FORBIDDEN];
/// From 272,000 tokens on, all of a question costs double. No token is shorter than a byte, and a little is added there.
const LONGEST_QUESTION: usize = 270_000;

const fn euros(input_cents: i64, output_cents: i64) -> Price {
    Price {
        input_cents,
        output_cents,
        currency: Currency::EUR,
    }
}

/// How much a model thinks before it answers. What it thinks is paid for and takes room from its answer. Sol has to
/// think at least a little.
fn effort(name: &str) -> &'static str {
    match name {
        "gpt-6-luna" => "none",
        _ => "low",
    }
}

pub struct OpenAi(Chat);

impl OpenAi {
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
        if prompt.instructions.len() + prompt.content.len() > LONGEST_QUESTION {
            return Err(Silence::Free);
        }
        let question = json!({
            "model": name,
            "messages": [
                { "role": "system", "content": prompt.instructions },
                { "role": "user", "content": prompt.content },
            ],
            "max_completion_tokens": prompt.max_output,
            // Every agent answers in JSON.
            "response_format": { "type": "json_object" },
            "reasoning_effort": effort(name),
            // The next three would otherwise follow the settings of the account. Kept there for later: no.
            "store": false,
            // A faster service costs double.
            "service_tier": "default",
            // Writing into their cache costs a quarter more. Without a place that is marked for it, nothing is written.
            "prompt_cache_options": { "mode": "explicit" },
        });
        self.0.ask(key, &question, (FREE, REFUSED)).await
    }
}

impl Connects for OpenAi {
    fn known(&self) -> Known {
        Known {
            name: NAME,
            hosted_in_eu: false,
            also_in_efta: false,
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

impl Provider for OpenAi {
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
    fn the_provider_openai_thinks_only_as_much_as_we_say() {
        assert_eq!(effort("gpt-6-luna"), "none");
        assert_eq!(effort("gpt-6.2-sol"), "low");
    }

    /// R-20: the usual address promises no place.
    #[test]
    fn r20_the_provider_openai_counts_as_outside_the_eu() {
        let openai = OpenAi::new().ok().unwrap_or_else(|| unreachable!());
        assert_eq!(openai.0.address, "https://api.openai.com/v1");
        assert!(!openai.known().hosted_in_eu);
    }
}
