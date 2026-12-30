//! Mistral, by key. What it offers, with the dates, is in `docs/architecture/integrations.md`.
//!
//! Built from the documentation. Nobody has tried it with a real key yet (step 2.0).

use std::pin::Pin;
use std::time::Duration;

use growthos_domain::Currency;
use growthos_domain::models::{Price, Prompt, Reply, Silence};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::fetch::{self, NoAuthorities};
use crate::models::Provider;
use crate::providers::{Connects, Known, NotTaken};
use crate::vault::Secret;

/// What it is called in Growth OS.
pub const NAME: &str = "Mistral";
/// The only address that Growth OS uses. The usual one promises no place at all (R-20, F24).
const ADDRESS: &str = "https://api.eu.mistral.ai";
/// Read on 30 December 2026. In whole cents for a million tokens, with the 10% for this address and rounded up, so that a
/// cost is never shown too low: €0.1275 and €0.51, and €0.595 and €1.785.
const MODELS: &[(&str, Price)] = &[
    ("mistral-large-4-0", euros(66, 197)),
    ("mistral-small-2603", euros(15, 57)),
];
/// How long a key is tried. The page waits ten seconds for our server, and has to hear that the provider was silent.
const PATIENCE: Duration = Duration::from_secs(8);
/// The longest answer, in bytes.
const LONGEST: usize = 2 * 1024 * 1024;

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

pub struct Mistral {
    client: Client,
    address: String,
}

impl Mistral {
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
    pub fn for_test(address: String) -> Result<Self, NoAuthorities> {
        Self::at(address)
    }

    fn at(address: String) -> Result<Self, NoAuthorities> {
        let client = fetch::way_out(fetch::Names::default())?;
        Ok(Self { client, address })
    }

    async fn once(&self, key: &Secret, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        // Nobody was asked with a key that cannot be one.
        let bearer = bearer(key).ok_or(Silence::Free)?;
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
        let asked = self
            .client
            .post(format!("{}/v1/chat/completions", self.address))
            .header(AUTHORIZATION, bearer)
            .header(CONTENT_TYPE, "application/json")
            .body(question.to_string());
        // Only when nobody was reached is it certain that it costs nothing.
        let answer = asked.send().await.map_err(|error| {
            if error.is_connect() {
                Silence::Free
            } else {
                Silence::Unsure
            }
        })?;
        match answer.status() {
            StatusCode::OK => {}
            // They refused before a model began: a request or a key that is wrong, no money, a limit, too many
            // requests. Only what the documentation names. After any other one a model may have worked.
            StatusCode::BAD_REQUEST
            | StatusCode::UNAUTHORIZED
            | StatusCode::PAYMENT_REQUIRED
            | StatusCode::FORBIDDEN
            | StatusCode::NOT_FOUND
            | StatusCode::UNPROCESSABLE_ENTITY
            | StatusCode::TOO_MANY_REQUESTS => return Err(Silence::Free),
            _ => return Err(Silence::Unsure),
        }
        let answer = read(answer).await.ok_or(Silence::Unsure)?;
        reply(&answer).ok_or(Silence::Unsure)
    }
}

/// Nothing when the key cannot stand there, because then it is not one of theirs.
fn bearer(key: &Secret) -> Option<HeaderValue> {
    let bearer = Zeroizing::new(format!("Bearer {}", key.read()));
    let mut bearer = HeaderValue::from_str(&bearer).ok()?;
    bearer.set_sensitive(true);
    Some(bearer)
}

/// Reads to the end, and stops where it is too long.
async fn read(mut answer: Response) -> Option<Value> {
    let mut bytes = Vec::new();
    while let Some(more) = answer.chunk().await.ok()? {
        if bytes.len() + more.len() > LONGEST {
            return None;
        }
        bytes.extend_from_slice(&more);
    }
    serde_json::from_slice(&bytes).ok()
}

/// What the model said, and what is paid for. Nothing when a part of that is missing.
fn reply(answer: &Value) -> Option<Reply> {
    let choice = &answer["choices"][0];
    if choice["finish_reason"] == "error" {
        return None;
    }
    let tokens = |which: &str| u32::try_from(answer["usage"][which].as_u64()?).ok();
    let reply = Reply {
        text: text(&choice["message"]["content"])?,
        input_tokens: tokens("prompt_tokens")?,
        output_tokens: tokens("completion_tokens")?,
    };
    // Where nothing was counted there stands 0, and an answer is never free.
    let is_counted = reply.input_tokens > 0 && (reply.output_tokens > 0 || reply.text.is_empty());
    is_counted.then_some(reply)
}

/// A model that thinks first answers in parts, and what it thought is not its answer.
fn text(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => Some(
            parts
                .iter()
                .filter(|part| part["type"] == "text")
                .filter_map(|part| part["text"].as_str())
                .collect(),
        ),
        _ => None,
    }
}

impl Connects for Mistral {
    fn known(&self) -> Known {
        Known {
            name: NAME,
            // It also runs in EFTA. Until the owner says that this counts, its models see no personal data (F24).
            hosted_in_eu: false,
            also_in_efta: true,
            models: MODELS,
        }
    }

    fn try_key<'a>(
        &'a self,
        key: &'a Secret,
    ) -> Pin<Box<dyn Future<Output = Result<(), NotTaken>> + Send + 'a>> {
        Box::pin(async move {
            let asked = self
                .client
                .get(format!("{}/v1/models", self.address))
                .header(AUTHORIZATION, bearer(key).ok_or(NotTaken::Refused)?)
                .timeout(PATIENCE);
            let answer = asked.send().await.map_err(|_| NotTaken::NoAnswer)?;
            match answer.status() {
                StatusCode::OK => Ok(()),
                StatusCode::UNAUTHORIZED => Err(NotTaken::Refused),
                StatusCode::PAYMENT_REQUIRED => Err(NotTaken::NoMoney),
                StatusCode::FORBIDDEN => Err(NotTaken::NotAllowed),
                _ => Err(NotTaken::NoAnswer),
            }
        })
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
        let mistral = Mistral::new().ok().map(|one| one.address);
        assert_eq!(mistral.as_deref(), Some("https://api.eu.mistral.ai"));
    }
}
