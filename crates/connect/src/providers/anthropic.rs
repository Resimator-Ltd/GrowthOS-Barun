//! Claude models of Anthropic, by key. What it offers, with the dates, is in `docs/architecture/integrations.md`.
//!
//! Built from the documentation. Nobody has tried it with a real key yet (step 2.0).

use std::pin::Pin;

use growthos_domain::Currency;
use growthos_domain::models::{Price, Prompt, Reply, Silence};
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use serde_json::{Value, json};

use crate::fetch::NoAuthorities;
use crate::models::Provider;
use crate::providers::chat::{self, Chat};
use crate::providers::{Connects, Known, NotTaken};
use crate::vault::Secret;

/// What it is called in Growth OS.
pub const NAME: &str = "Anthropic";
/// Its models run in any place that it has, or only in the USA. None of that is the EU (R-20).
const ADDRESS: &str = "https://api.anthropic.com";
/// What a question and an answer look like.
const VERSION: &str = "2026-10-21";
/// Read on 30 December 2026: $4 and $20, $2 and $10, and $0.10 and $0.50. The agents have limits in euros, so a dollar
/// counts as €0.95, as with `OpenAI`. In whole cents for a million tokens, rounded up.
const MODELS: &[(&str, Price)] = &[
    ("claude-opus-5-6", euros(380, 1_900)),
    ("claude-sonnet-5-6", euros(190, 950)),
    (HAIKU, euros(10, 48)),
];
const HAIKU: &str = "claude-haiku-5-5";
/// Above 100,000 tokens Haiku costs five times as much. No token is shorter than a byte, and a little is added there.
const LONGEST_FOR_HAIKU: usize = 95_000;
/// They refuse before a model begins: a request or a key that is wrong, no money, a limit, too many requests. When a model or a
/// check of what was asked refuses, it comes as an answer.
const FREE: &[StatusCode] = &[
    StatusCode::BAD_REQUEST,
    StatusCode::UNAUTHORIZED,
    StatusCode::PAYMENT_REQUIRED,
    StatusCode::FORBIDDEN,
    StatusCode::NOT_FOUND,
    StatusCode::PAYLOAD_TOO_LARGE,
    StatusCode::TOO_MANY_REQUESTS,
];

const fn euros(input_cents: i64, output_cents: i64) -> Price {
    Price {
        input_cents,
        output_cents,
        currency: Currency::EUR,
    }
}

fn shows(key: &Secret) -> Option<HeaderMap> {
    let version = HeaderValue::from_static(VERSION);
    Some(HeaderMap::from_iter([
        (
            HeaderName::from_static("x-api-key"),
            chat::secret(key.read())?,
        ),
        (HeaderName::from_static("anthropic-version"), version),
    ]))
}

pub struct Anthropic(Chat);

impl Anthropic {
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    pub fn new() -> Result<Self, NoAuthorities> {
        Chat::shown(ADDRESS.to_owned(), shows).map(Self)
    }

    /// Asks a server on this machine. For tests only.
    ///
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    #[cfg(feature = "testing")]
    pub fn for_test(address: String) -> Result<Self, NoAuthorities> {
        Chat::shown(address, shows).map(Self)
    }

    async fn once(&self, key: &Secret, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        let length = prompt.instructions.len() + prompt.content.len();
        if name == HAIKU && length > LONGEST_FOR_HAIKU {
            return Err(Silence::Free);
        }
        let mut question = json!({
            "model": name,
            "system": prompt.instructions,
            "messages": [{ "role": "user", "content": prompt.content }],
            "max_tokens": prompt.max_output,
            // What it thinks is paid for and takes room from its answer. The large ones cannot be told not to think.
            "output_config": { "effort": "low" },
            // The next two would otherwise follow the settings of the account, and could cost more.
            "service_tier": "standard_only",
            "inference_geo": "global",
        });
        if name == HAIKU {
            question["thinking"] = json!({ "type": "disabled" });
        }
        let answer = self.0.post("/v1/messages", key, &question, FREE).await?;
        reply(&answer).ok_or(Silence::Unsure)
    }
}

/// What the model said, and what is paid for. Nothing when a part of that is missing.
fn reply(answer: &Value) -> Option<Reply> {
    let count = |which: &str| answer["usage"][which].as_u64();
    // What it wrote into its cache or read from it is not in the first number. We ask for neither.
    let input = count("input_tokens")?
        .saturating_add(count("cache_creation_input_tokens").unwrap_or(0))
        .saturating_add(count("cache_read_input_tokens").unwrap_or(0));
    let text: String = answer["content"]
        .as_array()?
        .iter()
        .filter(|part| part["type"] == "text")
        .filter_map(|part| part["text"].as_str())
        .collect();
    // What stands there after a refusal is only the beginning of something.
    let is_refused = answer["stop_reason"] == "refusal";
    chat::counted(Reply {
        text: if is_refused {
            String::new()
        } else {
            unwrapped(&text).to_owned()
        },
        input_tokens: u32::try_from(input).ok()?,
        output_tokens: u32::try_from(count("output_tokens")?).ok()?,
    })
}

/// It has no way to ask for JSON without describing it, and then likes to put it between two marks for code.
fn unwrapped(text: &str) -> &str {
    let inside = text.trim().strip_prefix("```");
    let inside = inside.and_then(|text| text.strip_suffix("```"));
    inside.map_or(text, |text| {
        text.strip_prefix("json").unwrap_or(text).trim()
    })
}

impl Connects for Anthropic {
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

impl Provider for Anthropic {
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
    fn the_provider_anthropic_gives_json_without_the_marks_around_it() {
        for text in [
            "{\"found\": \"a\"}",
            "```json\n{\"found\": \"a\"}\n```",
            " ```\n{\"found\": \"a\"}\n```\n",
        ] {
            assert_eq!(unwrapped(text), "{\"found\": \"a\"}");
        }
        // Everything else is as the model wrote it, and marks inside of it stay.
        for text in ["```json\n{", "{\"found\": \"```x```\"}", ""] {
            assert_eq!(unwrapped(text), text);
        }
    }

    /// R-20: none of its places is the EU.
    #[test]
    fn r20_the_provider_anthropic_counts_as_outside_the_eu() {
        let anthropic = Anthropic::new().ok().unwrap_or_else(|| unreachable!());
        assert_eq!(anthropic.0.address, "https://api.anthropic.com");
        assert!(!anthropic.known().hosted_in_eu);
    }
}
