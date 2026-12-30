//! What the providers share whose models are asked in a chat over HTTP. Each one has the same shape and its own rules,
//! which stand in its adapter.

use std::time::Duration;

use growthos_domain::models::{Reply, Silence};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue};
use reqwest::{Client, Response, StatusCode};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::fetch::{self, NoAuthorities};
use crate::providers::NotTaken;
use crate::vault::Secret;

/// How long a key is tried. The page waits ten seconds for our server, and has to hear that the provider was silent.
const PATIENCE: Duration = Duration::from_secs(8);
/// The longest answer, in bytes.
const LONGEST: usize = 2 * 1024 * 1024;

/// One address, and nothing that an answer points to.
pub(super) struct Chat {
    client: Client,
    pub(super) address: String,
}

impl Chat {
    pub(super) fn at(address: String) -> Result<Self, NoAuthorities> {
        let client = fetch::way_out(fetch::Names::default())?;
        Ok(Self { client, address })
    }

    /// Asks once. `free` are the answers that certainly cost nothing, and after `refused` ones nobody should ask the same
    /// again. Each provider says for itself which these are. After any other one a model may have worked.
    pub(super) async fn ask(
        &self,
        key: &Secret,
        question: &Value,
        (free, refused): (&[StatusCode], &[StatusCode]),
    ) -> Result<Reply, Silence> {
        // Nobody was asked with a key that cannot be one.
        let bearer = bearer(key).ok_or(Silence::Free)?;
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
            status if free.contains(&status) => return Err(Silence::Free),
            status if refused.contains(&status) => return Err(Silence::Refused),
            _ => return Err(Silence::Unsure),
        }
        let answer = read(answer).await.ok_or(Silence::Unsure)?;
        reply(&answer).ok_or(Silence::Unsure)
    }

    /// Asks which models the key may use. That costs nothing.
    pub(super) async fn try_key(&self, key: &Secret) -> Result<(), NotTaken> {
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
        // It refused, and says so elsewhere. That is paid for, and is no answer that anybody can use.
        Value::Null => Some(String::new()),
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
