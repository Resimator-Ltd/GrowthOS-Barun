//! What the providers share whose models are asked over HTTP. Each one has its own rules, which stand in its adapter.

use std::time::Duration;

use growthos_domain::models::{Reply, Silence};
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue};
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

/// How a provider wants to be shown the key. Nothing when the key cannot stand there, because then it is not one of
/// theirs.
type Shows = fn(&Secret) -> Option<HeaderMap>;

/// One address, with the version when there is one, and nothing that an answer points to.
pub(super) struct Chat {
    client: Client,
    pub(super) address: String,
    shows: Shows,
    /// What it means for a key when the question which models there are is refused as wrong. Never in its words.
    bad_request: fn(&Value) -> NotTaken,
}

impl Chat {
    pub(super) fn at(address: String) -> Result<Self, NoAuthorities> {
        Self::shown(address, bearer, |_| NotTaken::NoAnswer)
    }

    pub(super) fn shown(
        address: String,
        shows: Shows,
        bad_request: fn(&Value) -> NotTaken,
    ) -> Result<Self, NoAuthorities> {
        let client = fetch::way_out(fetch::Names::default())?;
        Ok(Self {
            client,
            address,
            shows,
            bad_request,
        })
    }

    /// Asks a model in the shape that all but Anthropic and Google share.
    pub(super) async fn ask(
        &self,
        key: &Secret,
        question: &Value,
        ends: (&[StatusCode], &[StatusCode]),
    ) -> Result<Reply, Silence> {
        let answer = self.post("/chat/completions", key, question, ends).await?;
        reply(&answer).ok_or(Silence::Unsure)
    }

    /// Asks once. `free` are the answers that certainly cost nothing, and after `refused` ones nobody should ask the same
    /// again. Each provider says for itself which these are. After any other one a model may have worked.
    pub(super) async fn post(
        &self,
        path: &str,
        key: &Secret,
        question: &Value,
        (free, refused): (&[StatusCode], &[StatusCode]),
    ) -> Result<Value, Silence> {
        // Nobody was asked with a key that cannot be one.
        let shown = (self.shows)(key).ok_or(Silence::Free)?;
        let asked = self
            .client
            .post(format!("{}{path}", self.address))
            .headers(shown)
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
        read(answer).await.ok_or(Silence::Unsure)
    }

    /// Asks which models the key may use. That costs nothing.
    pub(super) async fn try_key(&self, key: &Secret) -> Result<(), NotTaken> {
        let asked = self
            .client
            .get(format!("{}/models", self.address))
            .headers((self.shows)(key).ok_or(NotTaken::Refused)?)
            .timeout(PATIENCE);
        let answer = asked.send().await.map_err(|_| NotTaken::NoAnswer)?;
        match answer.status() {
            StatusCode::OK => Ok(()),
            StatusCode::UNAUTHORIZED => Err(NotTaken::Refused),
            StatusCode::PAYMENT_REQUIRED => Err(NotTaken::NoMoney),
            StatusCode::FORBIDDEN => Err(NotTaken::NotAllowed),
            StatusCode::BAD_REQUEST => {
                let answer = read(answer).await.unwrap_or_default();
                Err((self.bad_request)(&answer))
            }
            _ => Err(NotTaken::NoAnswer),
        }
    }
}

fn bearer(key: &Secret) -> Option<HeaderMap> {
    let bearer = Zeroizing::new(format!("Bearer {}", key.read()));
    Some(HeaderMap::from_iter([(AUTHORIZATION, secret(&bearer)?)]))
}

/// It is left out wherever headers are written down.
pub(super) fn secret(value: &str) -> Option<HeaderValue> {
    let mut value = HeaderValue::from_str(value).ok()?;
    value.set_sensitive(true);
    Some(value)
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
    // It was interrupted, so another try can go better.
    let ends = choice["finish_reason"].as_str();
    if matches!(
        ends,
        Some("error" | "insufficient_system_resource" | "aborted")
    ) {
        return None;
    }
    let tokens = |which: &str| u32::try_from(answer["usage"][which].as_u64()?).ok();
    let reply = Reply {
        // What a filter left of an answer is none.
        text: if ends == Some("content_filter") {
            String::new()
        } else {
            text(&choice["message"]["content"])?
        },
        input_tokens: tokens("prompt_tokens")?,
        output_tokens: tokens("completion_tokens")?,
    };
    counted(reply)
}

/// Where nothing was counted there stands 0, and an answer is never free.
pub(super) fn counted(reply: Reply) -> Option<Reply> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// R-19: whoever writes a question down, now or later, leaves the key out.
    #[test]
    fn r19_no_provider_shows_a_key_to_whoever_writes_headers_down() {
        let key = Secret::new("an invented key".to_owned());
        let others = [
            crate::providers::anthropic::shows,
            crate::providers::google::shows,
        ];
        for shows in others.into_iter().chain([bearer as Shows]) {
            let shown = format!("{:?}", shows(&key));
            assert!(shown.contains("Sensitive"), "{shown}");
            assert!(!shown.contains("invented"));
        }
    }
}
