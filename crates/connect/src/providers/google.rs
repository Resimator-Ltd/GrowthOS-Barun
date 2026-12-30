//! Gemini models of Google, by key. What it offers, with the dates, is in `docs/architecture/integrations.md`.
//!
//! Built from the documentation. Nobody has tried it with a real key yet (step 2.0).

use std::pin::Pin;

use growthos_domain::Currency;
use growthos_domain::models::{Price, Prompt, Reply, Silence};
use reqwest::StatusCode;
use reqwest::header::{HeaderMap, HeaderName};
use serde_json::{Value, json};

use crate::fetch::NoAuthorities;
use crate::models::Provider;
use crate::providers::chat::{self, Chat};
use crate::providers::{Connects, Known, NotTaken};
use crate::vault::Secret;

/// What it is called in Growth OS.
pub const NAME: &str = "Google";
/// What is sent there may be stored in any country where Google is (R-20).
const ADDRESS: &str = "https://generativelanguage.googleapis.com/v1beta";
/// Read on 30 December 2026: $4 and $20, $1.50 and $7.50, and $0.30 and $2.50. The agents have limits in euros, so a dollar
/// counts as €0.95, as with `OpenAI`. In whole cents for a million tokens, rounded up.
const MODELS: &[(&str, Price)] = &[
    (CARBON, euros(380, 1_900)),
    ("gemini-helium", euros(143, 713)),
    (LITE, euros(29, 238)),
];
const CARBON: &str = "gemini-4-carbon";
const LITE: &str = "gemini-3.5-flash-lite";
/// Google takes nothing for any of these, and its documentation says so.
const FREE: &[StatusCode] = &[
    StatusCode::UNAUTHORIZED,
    StatusCode::PAYMENT_REQUIRED,
    StatusCode::FORBIDDEN,
    StatusCode::NOT_FOUND,
    StatusCode::TOO_MANY_REQUESTS,
    StatusCode::INTERNAL_SERVER_ERROR,
    StatusCode::SERVICE_UNAVAILABLE,
    StatusCode::GATEWAY_TIMEOUT,
];
/// A check of what was asked can say this, and would say it again. It is free too, and counts all the same, because a refusal
/// always does here.
const REFUSED: &[StatusCode] = &[StatusCode::BAD_REQUEST];

const fn euros(input_cents: i64, output_cents: i64) -> Price {
    Price {
        input_cents,
        output_cents,
        currency: Currency::EUR,
    }
}

/// How much a model thinks before it answers. What it thinks is paid for and takes room from its answer. The large one
/// has to think at least a little.
fn thinking(name: &str) -> &'static str {
    if name == CARBON { "low" } else { "minimal" }
}

pub(super) fn shows(key: &Secret) -> Option<HeaderMap> {
    let name = HeaderName::from_static("x-goog-api-key");
    Some(HeaderMap::from_iter([(name, chat::secret(key.read())?)]))
}

/// The question for the models is always the same. So when it is wrong, the key is, or the account cannot pay.
fn bad_request(answer: &Value) -> NotTaken {
    if answer["error"]["status"] == "FAILED_PRECONDITION" {
        NotTaken::NoMoney
    } else {
        NotTaken::Refused
    }
}

pub struct Google(Chat);

impl Google {
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    pub fn new() -> Result<Self, NoAuthorities> {
        Self::at(ADDRESS.to_owned())
    }

    /// Asks a server on this machine. For tests only.
    ///
    /// # Errors
    ///
    /// This machine has no list of trusted authorities.
    #[cfg(feature = "testing")]
    pub fn for_test(address: &str) -> Result<Self, NoAuthorities> {
        Self::at(format!("{address}/v1beta"))
    }

    fn at(address: String) -> Result<Self, NoAuthorities> {
        Chat::shown(address, shows, bad_request).map(Self)
    }

    async fn once(&self, key: &Secret, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        let mut question = json!({
            "model": name,
            "system_instruction": prompt.instructions,
            "input": prompt.content,
            // Every agent answers in JSON.
            "response_format": { "type": "text", "mime_type": "application/json" },
            "generation_config": {
                "max_output_tokens": prompt.max_output,
                "thinking_level": thinking(name),
            },
            // It would otherwise be kept for 55 days.
            "store": false,
            // A faster service costs more.
            "service_tier": "standard",
        });
        // From 12 January 2027 on, writing into the cache of the newer models costs a quarter more.
        if name != LITE {
            question["cache_control"] = json!({ "mode": "off" });
        }
        let ends = (FREE, REFUSED);
        let answer = self.0.post("/interactions", key, &question, ends).await?;
        reply(&answer)
    }
}

/// What the model said, and what is paid for.
fn reply(answer: &Value) -> Result<Reply, Silence> {
    match answer["status"].as_str() {
        // Also when it was cut off.
        Some("completed" | "incomplete") => {}
        // A check of what it answered can do this, and would do it again.
        Some("failed") => return Err(Silence::Refused),
        _ => return Err(Silence::Unsure),
    }
    let count = |which: &str| answer["usage"][which].as_u64();
    let sum = |one: &str, other: &str| {
        let sum = count(one)?.saturating_add(count(other).unwrap_or(0));
        u32::try_from(sum).ok()
    };
    let steps = answer["steps"].as_array().ok_or(Silence::Unsure)?;
    let said = steps.iter().filter(|step| step["type"] == "model_output");
    let parts = said.filter_map(|step| step["content"].as_array()).flatten();
    let text = parts
        .filter(|part| part["type"] == "text")
        .filter_map(|part| part["text"].as_str())
        .collect();
    // What it thought is not in the number of its answer, and costs the same.
    let output_tokens = sum("total_output_tokens", "total_thought_tokens");
    let input_tokens = sum("total_input_tokens", "total_tool_use_tokens");
    chat::counted(Reply {
        text,
        input_tokens: input_tokens.ok_or(Silence::Unsure)?,
        output_tokens: output_tokens.ok_or(Silence::Unsure)?,
    })
    .ok_or(Silence::Unsure)
}

impl Connects for Google {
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

impl Provider for Google {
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
    fn the_provider_google_thinks_only_as_much_as_we_say() {
        assert_eq!(thinking("gemini-4-carbon"), "low");
        assert_eq!(thinking("gemini-helium"), "minimal");
        assert_eq!(thinking("gemini-3.5-flash-lite"), "minimal");
    }

    /// R-20: it promises no place.
    #[test]
    fn r20_the_provider_google_counts_as_outside_the_eu() {
        let google = Google::new().ok().unwrap_or_else(|| unreachable!());
        let address = "https://generativelanguage.googleapis.com/v1beta";
        assert_eq!(google.0.address, address);
        assert!(!google.known().hosted_in_eu);
    }
}
