//! `DeepSeek`, by key. What it offers, with the dates, is in `docs/architecture/integrations.md`.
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
pub const NAME: &str = "DeepSeek";
/// It is in China, so personal data never goes there (R-20). It has no version in it.
const ADDRESS: &str = "https://api.deepseek.com";
/// Read on 30 December 2026: $1.32 and $3.96, and $0.30 and $1.20. Outside of its peak hours it takes half of that, which
/// nobody can count on. The agents have limits in euros, so a dollar counts as €0.95, as with `OpenAI`. In whole cents for a
/// million tokens, rounded up.
const MODELS: &[(&str, Price)] = &[
    ("deepseek-v4-pro", euros(126, 377)),
    ("deepseek-flash", euros(29, 114)),
];
/// They refuse before a model begins: a wrong key or value, no money, too many requests.
const FREE: &[StatusCode] = &[
    StatusCode::UNAUTHORIZED,
    StatusCode::PAYMENT_REQUIRED,
    StatusCode::UNPROCESSABLE_ENTITY,
    StatusCode::TOO_MANY_REQUESTS,
];

/// Its check of what was asked says this, and would say it again. That check is paid for.
const REFUSED: &[StatusCode] = &[StatusCode::BAD_REQUEST];

const fn euros(input_cents: i64, output_cents: i64) -> Price {
    Price {
        input_cents,
        output_cents,
        currency: Currency::EUR,
    }
}

/// How much a model thinks before it answers. What it thinks is paid for and takes room from its answer, and both think a
/// lot when they are told nothing.
fn effort(name: &str) -> &'static str {
    match name {
        "deepseek-flash" => "none",
        _ => "low",
    }
}

pub struct DeepSeek(Chat);

impl DeepSeek {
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
        Chat::at(address.to_owned()).map(Self)
    }

    async fn once(&self, key: &Secret, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        let question = json!({
            "model": name,
            "messages": [
                { "role": "system", "content": prompt.instructions },
                { "role": "user", "content": prompt.content },
            ],
            "max_tokens": prompt.max_output,
            // Every agent answers in JSON.
            "response_format": { "type": "json_object" },
            "reasoning_effort": effort(name),
        });
        self.0.ask(key, &question, (FREE, REFUSED)).await
    }
}

impl Connects for DeepSeek {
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

impl Provider for DeepSeek {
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
    fn the_provider_deepseek_thinks_only_as_much_as_we_say() {
        assert_eq!(effort("deepseek-flash"), "none");
        assert_eq!(effort("deepseek-v4-pro"), "low");
    }

    /// R-20.
    #[test]
    fn r20_the_provider_deepseek_counts_as_outside_the_eu() {
        let deepseek = DeepSeek::new().ok().unwrap_or_else(|| unreachable!());
        assert_eq!(deepseek.0.address, "https://api.deepseek.com");
        assert!(!deepseek.known().hosted_in_eu);
    }
}
