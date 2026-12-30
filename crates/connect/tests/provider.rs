//! The adapter of each provider, against a server on this machine that answers as its documentation says. No paid
//! call is made, and no real key is used.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};

use growthos_connect::models::{
    Asks, Connected, Kind, NewModel, Provider, add_model, add_provider, give_key,
};
use growthos_connect::providers::anthropic::Anthropic;
use growthos_connect::providers::deepseek::DeepSeek;
use growthos_connect::providers::google::Google;
use growthos_connect::providers::mistral::Mistral;
use growthos_connect::providers::openai::OpenAi;
use growthos_connect::vault::{Secret, Vault};
use growthos_domain::models::{Models, Price, Prompt, Reply, Silence};
use growthos_domain::{Currency, ProviderId};
use growthos_store::Work;
use growthos_store::testing::{self, TestDatabase};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

/// Invented. No service knows it. With a sign in every few letters, so that a part of it is found nowhere else.
const KEY: &str = "Q7~vX!2m~Z9!kP~4t!Lw~8R!jH";
const SMALL: &str = "mistral-small-2603";
const PROMPT: Prompt<'static> = Prompt {
    instructions: "Answer in JSON.",
    content: "What do we cook?",
    max_output: 900,
};
const IN_JSON: &str = include_str!("documented/mistral-json.json");
const FROM_CLAUDE: &str = include_str!("documented/claude-message.json");
const FROM_DEEPSEEK: &str = include_str!("documented/deepseek-chat.json");
const FROM_GOOGLE: &str = include_str!("documented/gemini-interaction.json");
const FROM_OPENAI: &str = include_str!("documented/openai-chat.json");
const THINKING: &str = include_str!("documented/mistral-thinking.json");

/// Everything that any part of the program logs, also what production leaves out.
static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());

struct Log;

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        Write::write(&mut *LOG.lock().unwrap(), bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A server that says the same to everybody, and remembers what it was asked.
struct Server {
    address: String,
    asked: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// `says` is all of the answer as it goes over the wire.
    async fn new(says: String) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let remember = asked.clone();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = Vec::new();
                let mut part = [0; 4_096];
                while !is_whole(&request) {
                    match stream.read(&mut part).await {
                        Ok(length @ 1..) => request.extend_from_slice(&part[..length]),
                        _ => break,
                    }
                }
                let request = String::from_utf8(request).unwrap();
                remember.lock().unwrap().push(request);
                let _ = stream.write_all(says.as_bytes()).await;
            }
        });
        Self { address, asked }
    }

    async fn with(status: &str, body: &str) -> Self {
        let length = body.len();
        Self::new(format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\
             Connection: close\r\n\r\n{body}"
        ))
        .await
    }

    async fn ask(&self) -> Result<Reply, Silence> {
        let mistral = Mistral::for_test(&self.address).unwrap();
        mistral
            .ask(&Secret::new(KEY.to_owned()), SMALL, PROMPT)
            .await
    }

    async fn ask_openai(&self, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        let openai = OpenAi::for_test(&self.address).unwrap();
        openai.ask(&Secret::new(KEY.to_owned()), name, prompt).await
    }

    async fn ask_deepseek(&self, name: &str) -> Result<Reply, Silence> {
        let deepseek = DeepSeek::for_test(&self.address).unwrap();
        let key = Secret::new(KEY.to_owned());
        deepseek.ask(&key, name, PROMPT).await
    }

    async fn ask_google(&self, name: &str) -> Result<Reply, Silence> {
        let google = Google::for_test(&self.address).unwrap();
        google.ask(&Secret::new(KEY.to_owned()), name, PROMPT).await
    }

    async fn ask_claude(&self, name: &str, prompt: Prompt<'_>) -> Result<Reply, Silence> {
        let anthropic = Anthropic::for_test(&self.address).unwrap();
        let key = Secret::new(KEY.to_owned());
        anthropic.ask(&key, name, prompt).await
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }
}

fn is_whole(request: &[u8]) -> bool {
    let request = String::from_utf8_lossy(request);
    let Some((head, body)) = request.split_once("\r\n\r\n") else {
        return false;
    };
    let head = head.to_ascii_lowercase();
    let length = head
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "));
    body.len() >= length.map_or(0, |length| length.parse().unwrap())
}

#[tokio::test]
async fn provider_mistral_is_asked_as_its_documentation_says() {
    let server = Server::with("200 OK", IN_JSON).await;
    let reply = server.ask().await.ok().unwrap();
    assert!(reply.text.contains("Boeuf Bourguignon"));
    assert!(serde_json::from_str::<Value>(&reply.text).is_ok());
    assert_eq!((reply.input_tokens, reply.output_tokens), (21, 107));

    let asked = server.asked();
    let [request] = &asked[..] else {
        panic!("one call")
    };
    let (head, body) = request.split_once("\r\n\r\n").unwrap();
    assert!(head.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
    assert!(head.contains(&format!("authorization: Bearer {KEY}")));
    assert!(head.contains("content-type: application/json"));
    let body: Value = serde_json::from_str(body).unwrap();
    assert_eq!(
        body,
        json!({
            "model": SMALL,
            "messages": [
                { "role": "system", "content": "Answer in JSON." },
                { "role": "user", "content": "What do we cook?" },
            ],
            "max_tokens": 900,
            "response_format": { "type": "json_object" },
            "reasoning_effort": "none",
        })
    );
}

/// What a model thought is no answer, and it is paid for all the same.
#[tokio::test]
async fn provider_mistral_leaves_out_what_a_model_thought() {
    let reply = Server::with("200 OK", THINKING)
        .await
        .ask()
        .await
        .ok()
        .unwrap();
    assert_eq!(reply.text, "John is 10.");
    assert_eq!((reply.input_tokens, reply.output_tokens), (77, 1_114));
}

/// An answer that was cut off is paid for. It comes as it is, and half of an object is no JSON, so the router does not
/// take it for a whole one.
#[tokio::test]
async fn provider_mistral_gives_an_answer_that_was_cut_off_as_it_is() {
    let mut answer: Value = serde_json::from_str(IN_JSON).unwrap();
    let choice = &mut answer["choices"][0];
    choice["finish_reason"] = "length".into();
    let whole = choice["message"]["content"].as_str().unwrap().to_owned();
    let half = &whole[..whole.len() / 2];
    choice["message"]["content"] = half.into();
    let server = Server::with("200 OK", &answer.to_string()).await;
    let reply = server.ask().await.ok().unwrap();
    assert_eq!(reply.text, half);
    assert_eq!((reply.input_tokens, reply.output_tokens), (21, 107));
    assert!(serde_json::from_str::<Value>(&reply.text).is_err());
}

/// R-26: only what is certainly free counts as nothing. Everything else counts as the most that it can cost.
#[tokio::test]
async fn provider_mistral_that_gives_no_answer_costs_nothing_only_when_that_is_certain() {
    let error = |code: &str, message: &str, status: u16| {
        json!({ "object": "error", "message": message, "type": "error", "param": null,
                "code": code, "raw_status_code": status })
        .to_string()
    };
    let refused = r#"{"detail": "Invalid API Key"}"#.to_owned();
    let failed = IN_JSON.replace(r#""finish_reason": "stop""#, r#""finish_reason": "error""#);
    let uncounted = IN_JSON.replace("completion_tokens", "tokens");
    let nothing_in = IN_JSON.replace(r#""prompt_tokens": 21"#, r#""prompt_tokens": 0"#);
    let nothing_out = IN_JSON.replace(r#""completion_tokens": 107"#, r#""completion_tokens": 0"#);
    assert!(nothing_in != IN_JSON && nothing_out != IN_JSON);
    assert!(failed != IN_JSON && uncounted != IN_JSON);
    // It could be read, but not all of it is.
    let too_long = format!("{}{IN_JSON}", " ".repeat(3 * 1024 * 1024));
    let limit = error("2313", "Spending limit reached.", 402);
    let model = error("1500", "Invalid model: x", 400);
    let too_many = error("1300", "Rate limit exceeded", 429);
    let no_room = error("3505", "Not enough capacity available", 503);
    for (status, body, silence) in [
        ("400 Bad Request", &model, Silence::Free),
        ("401 Unauthorized", &refused, Silence::Free),
        ("402 Payment Required", &limit, Silence::Free),
        ("403 Forbidden", &refused, Silence::Free),
        ("404 Not Found", &model, Silence::Free),
        ("422 Unprocessable Entity", &model, Silence::Free),
        ("429 Too Many Requests", &too_many, Silence::Free),
        // Nobody says that these are free, and after some of them a model may have worked.
        ("408 Request Timeout", &String::new(), Silence::Unsure),
        ("409 Conflict", &String::new(), Silence::Unsure),
        ("499 Client Closed Request", &String::new(), Silence::Unsure),
        ("500 Internal Server Error", &no_room, Silence::Unsure),
        ("503 Service Unavailable", &no_room, Silence::Unsure),
        ("504 Gateway Timeout", &String::new(), Silence::Unsure),
        ("200 OK", &failed, Silence::Unsure),
        ("200 OK", &uncounted, Silence::Unsure),
        ("200 OK", &nothing_in, Silence::Unsure),
        ("200 OK", &nothing_out, Silence::Unsure),
        ("200 OK", &"no JSON".to_owned(), Silence::Unsure),
        ("200 OK", &"{}".to_owned(), Silence::Unsure),
        ("200 OK", &too_long, Silence::Unsure),
    ] {
        let server = Server::with(status, body).await;
        assert_eq!(server.ask().await.err(), Some(silence), "{status}");
        assert_eq!(server.asked().len(), 1, "it asks once");
    }
    // It hung up in the middle of the answer.
    let cut = "HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\n{".to_owned();
    assert_eq!(
        Server::new(cut).await.ask().await.err(),
        Some(Silence::Unsure)
    );
    assert_eq!(
        Server::new(String::new()).await.ask().await.err(),
        Some(Silence::Unsure)
    );
    // Nobody is there.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let nobody = Mistral::for_test(&address).unwrap();
    let key = Secret::new(KEY.to_owned());
    assert_eq!(
        nobody.ask(&key, SMALL, PROMPT).await.err(),
        Some(Silence::Free)
    );
}

/// A key goes nowhere but to the address in the program.
#[tokio::test]
async fn provider_mistral_never_takes_a_key_to_where_an_answer_points() {
    let elsewhere = Server::with("200 OK", IN_JSON).await;
    for status in ["302 Found", "307 Temporary Redirect"] {
        let server = Server::new(format!(
            "HTTP/1.1 {status}\r\nLocation: {}/v1/chat/completions\r\nContent-Length: 0\r\n\r\n",
            elsewhere.address
        ))
        .await;
        assert_eq!(server.ask().await.err(), Some(Silence::Unsure));
    }
    assert!(elsewhere.asked().is_empty());
}

#[tokio::test]
async fn provider_mistral_is_not_asked_with_a_key_that_cannot_be_one() {
    let server = Server::with("200 OK", IN_JSON).await;
    let mistral = Mistral::for_test(&server.address).unwrap();
    let key = Secret::new("two\nlines".to_owned());
    assert_eq!(
        mistral.ask(&key, SMALL, PROMPT).await.err(),
        Some(Silence::Free)
    );
    assert!(server.asked().is_empty());
}

#[tokio::test]
async fn provider_openai_is_asked_as_its_documentation_says() {
    let server = Server::with("200 OK", FROM_OPENAI).await;
    for (name, effort) in [("gpt-6.2-sol", "low"), ("gpt-6-luna", "none")] {
        let reply = server.ask_openai(name, PROMPT).await.ok().unwrap();
        assert_eq!(reply.text, "Hello! How can I assist you today?");
        assert_eq!((reply.input_tokens, reply.output_tokens), (19, 10));
        let asked = server.asked();
        let (head, body) = asked.last().unwrap().split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"));
        assert!(head.contains(&format!("authorization: Bearer {KEY}")));
        let body: Value = serde_json::from_str(body).unwrap();
        // It keeps nothing for later, costs the usual price, and writes nothing into the cache, which would cost more.
        assert_eq!(
            body,
            json!({
                "model": name,
                "messages": [
                    { "role": "system", "content": "Answer in JSON." },
                    { "role": "user", "content": "What do we cook?" },
                ],
                "max_completion_tokens": 900,
                "response_format": { "type": "json_object" },
                "reasoning_effort": effort,
                "store": false,
                "service_tier": "default",
                "prompt_cache_options": { "mode": "explicit" },
            })
        );
    }
}

/// R-26: a refusal of the model is paid for, and what it cost is known.
#[tokio::test]
async fn provider_openai_that_refuses_to_answer_costs_what_it_counted() {
    let mut answer: Value = serde_json::from_str(FROM_OPENAI).unwrap();
    let message = &mut answer["choices"][0]["message"];
    message["content"] = Value::Null;
    message["refusal"] = "I cannot help with that.".into();
    let server = Server::with("200 OK", &answer.to_string()).await;
    let reply = server.ask_openai("gpt-6-luna", PROMPT).await.ok().unwrap();
    assert_eq!(reply.text, "");
    assert_eq!((reply.input_tokens, reply.output_tokens), (19, 10));
}

/// R-26: only what its documentation says is refused before a model begins counts as nothing.
#[tokio::test]
async fn provider_openai_that_gives_no_answer_costs_nothing_only_when_that_is_certain() {
    let error = |code: &str| {
        json!({ "error": { "message": "No.", "type": "invalid_request_error", "param": null, "code": code } })
            .to_string()
    };
    for (status, code, silence) in [
        ("401 Unauthorized", "invalid_api_key", Silence::Free),
        ("404 Not Found", "model_not_found", Silence::Free),
        (
            "429 Too Many Requests",
            "credit_balance_exhausted",
            Silence::Free,
        ),
        ("429 Too Many Requests", "slow_down", Silence::Free),
        // It can come after the model has read all of it, and it would come again.
        ("400 Bad Request", "content_policy", Silence::Refused),
        (
            "403 Forbidden",
            "misalignment_policy_violation",
            Silence::Refused,
        ),
        ("500 Internal Server Error", "server_error", Silence::Unsure),
        (
            "503 Service Unavailable",
            "server_is_overloaded",
            Silence::Unsure,
        ),
    ] {
        let server = Server::with(status, &error(code)).await;
        let silent = server.ask_openai("gpt-6-luna", PROMPT).await.err();
        assert_eq!(silent, Some(silence), "{status} {code}");
        assert_eq!(server.asked().len(), 1, "it asks once");
    }
}

/// R-26: above a certain length all of it costs double, which no price here says.
#[tokio::test]
async fn provider_openai_is_not_asked_what_costs_double() {
    let server = Server::with("200 OK", FROM_OPENAI).await;
    let instructions = "x".repeat(20_000);
    for (length, is_asked) in [(250_000, true), (250_001, false)] {
        let content = "x".repeat(length);
        let prompt = Prompt {
            instructions: &instructions,
            content: &content,
            max_output: 900,
        };
        let answer = server.ask_openai("gpt-6.2-sol", prompt).await;
        assert_eq!(answer.is_ok(), is_asked);
        assert_eq!(server.asked().len(), 1);
    }
}

#[tokio::test]
async fn provider_claude_is_asked_as_its_documentation_says() {
    let server = Server::with("200 OK", FROM_CLAUDE).await;
    for name in ["claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5"] {
        let reply = server.ask_claude(name, PROMPT).await.ok().unwrap();
        assert_eq!(reply.text, "Hi! My name is Claude.");
        // With what it read from its cache and wrote into it.
        assert_eq!((reply.input_tokens, reply.output_tokens), (6_197, 503));
        let asked = server.asked();
        let (head, body) = asked.last().unwrap().split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /v1/messages HTTP/1.1\r\n"));
        assert!(head.contains(&format!("x-api-key: {KEY}\r\n")));
        assert!(head.contains("anthropic-version: 2026-10-21\r\n"));
        assert!(!head.contains("authorization"));
        let mut says = json!({
            "model": name,
            "system": "Answer in JSON.",
            "messages": [{ "role": "user", "content": "What do we cook?" }],
            "max_tokens": 900,
            "output_config": { "effort": "low" },
            // Neither the faster service nor one place, which both cost more.
            "service_tier": "standard_only",
            "inference_geo": "global",
        });
        if name == "claude-haiku-5-5" {
            says["thinking"] = json!({ "type": "disabled" });
        }
        assert_eq!(serde_json::from_str::<Value>(body).unwrap(), says);
    }
}

/// What it thought is no answer, a beginning before a refusal is none either, and both are paid for.
#[tokio::test]
async fn provider_claude_gives_only_an_answer_and_counts_everything() {
    let mut answer: Value = serde_json::from_str(FROM_CLAUDE).unwrap();
    answer["content"] = json!([
        { "type": "thinking", "thinking": "Let me see.", "signature": "x" },
        // A kind that comes later is no answer either.
        { "type": "another", "text": "Not this." },
        { "type": "text", "text": "```json\n{\"found\":" },
        { "type": "text", "text": " \"a\"}\n```" },
    ]);
    for (stop, text) in [
        ("end_turn", "```json\n{\"found\": \"a\"}\n```"),
        ("refusal", ""),
    ] {
        answer["stop_reason"] = stop.into();
        let server = Server::with("200 OK", &answer.to_string()).await;
        let reply = server.ask_claude("claude-haiku-5-5", PROMPT).await;
        let reply = reply.ok().unwrap();
        assert_eq!(reply.text, text);
        assert_eq!((reply.input_tokens, reply.output_tokens), (6_197, 503));
    }
}

/// R-26: only what is refused before a model begins counts as nothing.
#[tokio::test]
async fn provider_claude_that_gives_no_answer_costs_nothing_only_when_that_is_certain() {
    let error = |kind: &str| {
        json!({ "type": "error", "error": { "type": kind, "message": "No." }, "request_id": "x" })
            .to_string()
    };
    let uncounted = FROM_CLAUDE.replace("\"output_tokens\"", "\"tokens\"");
    assert!(uncounted != FROM_CLAUDE);
    for (status, body, silence) in [
        (
            "400 Bad Request",
            error("invalid_request_error"),
            Silence::Free,
        ),
        (
            "401 Unauthorized",
            error("authentication_error"),
            Silence::Free,
        ),
        (
            "402 Payment Required",
            error("billing_error"),
            Silence::Free,
        ),
        ("403 Forbidden", error("permission_error"), Silence::Free),
        ("404 Not Found", error("not_found_error"), Silence::Free),
        (
            "413 Payload Too Large",
            error("request_too_large"),
            Silence::Free,
        ),
        (
            "429 Too Many Requests",
            error("rate_limit_error"),
            Silence::Free,
        ),
        (
            "500 Internal Server Error",
            error("api_error"),
            Silence::Unsure,
        ),
        (
            "504 Gateway Timeout",
            error("timeout_error"),
            Silence::Unsure,
        ),
        ("529 Overloaded", error("overloaded_error"), Silence::Unsure),
        ("200 OK", uncounted, Silence::Unsure),
        ("200 OK", "{}".to_owned(), Silence::Unsure),
    ] {
        let server = Server::with(status, &body).await;
        let silent = server.ask_claude("claude-sonnet-5-6", PROMPT).await.err();
        assert_eq!(silent, Some(silence), "{status}");
        assert_eq!(server.asked().len(), 1, "it asks once");
    }
}

/// R-26: a long question costs five times as much with the small model, which no price here says.
#[tokio::test]
async fn provider_claude_is_not_asked_what_costs_five_times_as_much() {
    let server = Server::with("200 OK", FROM_CLAUDE).await;
    let content = "x".repeat(95_000);
    for (name, instructions, is_asked) in [
        ("claude-haiku-5-5", "", true),
        ("claude-haiku-5-5", "x", false),
        ("claude-sonnet-5-6", "x", true),
    ] {
        let prompt = Prompt {
            instructions,
            content: &content,
            max_output: 900,
        };
        let before = server.asked().len();
        assert_eq!(server.ask_claude(name, prompt).await.is_ok(), is_asked);
        assert_eq!(server.asked().len() > before, is_asked);
    }
}

#[tokio::test]
async fn provider_deepseek_is_asked_as_its_documentation_says() {
    let server = Server::with("200 OK", FROM_DEEPSEEK).await;
    for (name, effort) in [("deepseek-v4-pro", "low"), ("deepseek-flash", "none")] {
        let reply = server.ask_deepseek(name).await.ok().unwrap();
        assert_eq!(reply.text, "Hello! 👋 How can I help you today?");
        assert_eq!((reply.input_tokens, reply.output_tokens), (7, 11));
        let asked = server.asked();
        let (head, body) = asked.last().unwrap().split_once("\r\n\r\n").unwrap();
        // It has no version in its address.
        assert!(head.starts_with("POST /chat/completions HTTP/1.1\r\n"));
        assert!(head.contains(&format!("authorization: Bearer {KEY}")));
        let body: Value = serde_json::from_str(body).unwrap();
        assert_eq!(
            body,
            json!({
                "model": name,
                "messages": [
                    { "role": "system", "content": "Answer in JSON." },
                    { "role": "user", "content": "What do we cook?" },
                ],
                "max_tokens": 900,
                "response_format": { "type": "json_object" },
                "reasoning_effort": effort,
            })
        );
    }
}

/// R-26: why an answer ended says whether it is one, and whether another try can go better.
#[tokio::test]
async fn provider_deepseek_that_was_interrupted_is_silent_and_one_that_was_filtered_refused() {
    for (why, comes) in [
        ("insufficient_system_resource", Err(Silence::Unsure)),
        ("aborted", Err(Silence::Unsure)),
        ("content_filter", Ok("")),
        ("length", Ok("Hello! 👋 How can I help you today?")),
    ] {
        let answer = FROM_DEEPSEEK.replace("\"stop\"", &format!("\"{why}\""));
        assert!(answer != FROM_DEEPSEEK);
        let server = Server::with("200 OK", &answer).await;
        let reply = server.ask_deepseek("deepseek-flash").await;
        let reply = reply.map(|reply| (reply.text, reply.input_tokens, reply.output_tokens));
        let comes = comes.map(|text| (text.to_owned(), 7, 11));
        assert_eq!(reply, comes, "{why}");
    }
}

/// R-26: only what its documentation says is refused before a model begins counts as nothing.
#[tokio::test]
async fn provider_deepseek_that_gives_no_answer_costs_nothing_only_when_that_is_certain() {
    for (status, silence) in [
        // "Content Exists Risk", and it would come again.
        ("400 Bad Request", Silence::Refused),
        ("401 Unauthorized", Silence::Free),
        ("402 Payment Required", Silence::Free),
        ("422 Unprocessable Entity", Silence::Free),
        ("429 Too Many Requests", Silence::Free),
        ("403 Forbidden", Silence::Unsure),
        ("500 Internal Server Error", Silence::Unsure),
        ("503 Service Unavailable", Silence::Unsure),
        ("504 Gateway Timeout", Silence::Unsure),
    ] {
        let server = Server::with(status, "{}").await;
        let silent = server.ask_deepseek("deepseek-flash").await.err();
        assert_eq!(silent, Some(silence), "{status}");
        assert_eq!(server.asked().len(), 1, "it asks once");
    }
}

#[tokio::test]
async fn provider_google_is_asked_as_its_documentation_says() {
    let server = Server::with("200 OK", FROM_GOOGLE).await;
    for (name, thinks) in [
        ("gemini-4-carbon", "low"),
        ("gemini-helium", "minimal"),
        ("gemini-3.5-flash-lite", "minimal"),
    ] {
        let reply = server.ask_google(name).await.ok().unwrap();
        assert!(reply.text.starts_with("Hello! I'm doing well"));
        // R-26: 23 for the answer, and 49 for what it thought, which stand in two numbers.
        assert_eq!((reply.input_tokens, reply.output_tokens), (7, 72));
        let asked = server.asked();
        let (head, body) = asked.last().unwrap().split_once("\r\n\r\n").unwrap();
        assert!(head.starts_with("POST /v1beta/interactions HTTP/1.1\r\n"));
        assert!(head.contains(&format!("x-goog-api-key: {KEY}\r\n")));
        assert!(!head.contains("authorization"));
        let mut says = json!({
            "model": name,
            "system_instruction": "Answer in JSON.",
            "input": "What do we cook?",
            "response_format": { "type": "text", "mime_type": "application/json" },
            "generation_config": { "max_output_tokens": 900, "thinking_level": thinks },
            "store": false,
            "service_tier": "standard",
        });
        // Those that will cost more when they write into their cache are told not to.
        if name.starts_with("gemini-4") || name == "gemini-helium" {
            says["cache_control"] = json!({ "mode": "off" });
        }
        assert_eq!(serde_json::from_str::<Value>(body).unwrap(), says);
    }
}

/// Only what the model says is an answer, in as many parts as it comes.
#[tokio::test]
async fn provider_google_gives_only_an_answer_and_says_how_it_ended() {
    let mut answer: Value = serde_json::from_str(FROM_GOOGLE).unwrap();
    answer["steps"] = json!([
        { "type": "thought", "signature": "x", "summary": [{ "type": "text", "text": "Let me see." }] },
        { "type": "another", "content": [{ "type": "text", "text": "Not this." }] },
        { "type": "model_output", "content": [
            { "type": "text", "text": "{\"found\":" },
            { "type": "another", "text": "Nor this." },
        ] },
        { "type": "model_output", "content": [{ "type": "text", "text": " \"a\"}" }] },
    ]);
    for (status, comes) in [
        ("completed", Ok("{\"found\": \"a\"}")),
        ("incomplete", Ok("{\"found\": \"a\"}")),
        ("failed", Err(Silence::Refused)),
        ("cancelled", Err(Silence::Unsure)),
        ("in_progress", Err(Silence::Unsure)),
    ] {
        answer["status"] = status.into();
        let server = Server::with("200 OK", &answer.to_string()).await;
        let reply = server.ask_google("gemini-helium").await;
        assert_eq!(reply.map(|reply| reply.text), comes.map(str::to_owned));
    }
    // R-26: an answer that nobody counted.
    answer["status"] = "completed".into();
    answer["usage"] = json!({});
    let server = Server::with("200 OK", &answer.to_string()).await;
    let reply = server.ask_google("gemini-helium").await;
    assert_eq!(reply.err(), Some(Silence::Unsure));
}

/// R-26: only what its documentation says is refused before a model begins counts as nothing.
#[tokio::test]
async fn provider_google_that_gives_no_answer_costs_nothing_only_when_that_is_certain() {
    for (status, silence) in [
        ("400 Bad Request", Silence::Refused),
        ("401 Unauthorized", Silence::Free),
        ("402 Payment Required", Silence::Free),
        ("403 Forbidden", Silence::Free),
        ("404 Not Found", Silence::Free),
        ("429 Too Many Requests", Silence::Free),
        ("500 Internal Server Error", Silence::Free),
        ("503 Service Unavailable", Silence::Free),
        ("504 Gateway Timeout", Silence::Free),
        ("409 Conflict", Silence::Unsure),
    ] {
        let server = Server::with(status, "{}").await;
        let silent = server.ask_google("gemini-helium").await.err();
        assert_eq!(silent, Some(silence), "{status}");
        assert_eq!(server.asked().len(), 1, "it asks once");
    }
}

/// R-19: the key comes from the vault for one call, and stands nowhere afterwards. Without one nobody is asked.
#[tokio::test]
async fn provider_r19_is_asked_with_the_key_from_the_vault_and_never_without() {
    tracing_subscriber::fmt()
        .with_max_level(tracing_subscriber::filter::LevelFilter::TRACE)
        .with_ansi(false)
        .with_writer(|| Log)
        .init();
    let server = Server::with("200 OK", IN_JSON).await;
    let refused = Server::with("401 Unauthorized", KEY).await;
    let database = TestDatabase::new().await;
    let workspace = database.store().create_workspace("One").await.unwrap();
    let vault = Arc::new(Vault::for_test().unwrap());
    let mut work = database.store().begin(workspace).await.unwrap();
    let mut models = Vec::new();
    let mut providers: HashMap<String, Arc<dyn Provider>> = HashMap::new();
    for (name, address) in [("Mistral", &server.address), ("Refuses", &refused.address)] {
        let provider = add_provider(&mut work, name, true).await.unwrap();
        let model = NewModel {
            provider,
            name: SMALL,
            kind: Kind::Language,
            hosted_in_eu: true,
            allowed_for_personal_data: false,
            price: Price {
                input_cents: 15,
                output_cents: 57,
                currency: Currency::EUR,
            },
        };
        models.push((provider, add_model(&mut work, model).await.unwrap()));
        let adapter = Mistral::for_test(address).unwrap();
        providers.insert(name.to_owned(), Arc::new(adapter));
    }
    work.commit().await.unwrap();
    let connected = |vault: &Arc<Vault>| Connected {
        store: database.store().clone(),
        workspace,
        asks: Some(Asks {
            providers: providers.clone(),
            vault: vault.clone(),
        }),
    };
    let worker = connected(&vault);
    let ask = async |at: usize| worker.ask(models[at].1, PROMPT).await;
    assert_eq!(ask(0).await.err(), Some(Silence::Free));
    assert!(server.asked().is_empty(), "it has no key yet");

    let mut work = database.store().begin(workspace).await.unwrap();
    for (provider, _) in &models {
        let key = Secret::new(KEY.to_owned());
        assert!(give_key(&mut work, &vault, *provider, &key).await.unwrap());
    }
    work.commit().await.unwrap();
    let reply = ask(0).await.ok().unwrap();
    assert!(server.asked()[0].contains(&format!("Bearer {KEY}\r\n")));
    testing::holds_none_of(KEY.as_bytes(), reply.text.as_bytes(), "the answer");
    // What a provider says about a wrong key can repeat it.
    assert_eq!(ask(1).await.err(), Some(Silence::Free));
    assert_eq!(refused.asked().len(), 1);

    // Another master key opens nothing, and then nobody is asked. The web server has none, and shows them all the same.
    let other = connected(&Arc::new(Vault::for_test().unwrap()));
    let shows = Connected {
        asks: None,
        ..connected(&vault)
    };
    for silent in [other, shows] {
        let answer = silent.ask(models[0].1, PROMPT).await;
        assert_eq!(answer.err(), Some(Silence::Free));
        assert_eq!(silent.all().await.unwrap().len(), 2);
    }
    assert_eq!(server.asked().len(), 1);
    // Another one is shown the key in a place of its own.
    server.ask_claude("claude-haiku-5-5", PROMPT).await.err();
    assert!(server.asked()[1].contains(&format!("x-api-key: {KEY}\r\n")));

    let log = LOG.lock().unwrap().clone();
    assert!(
        !log.is_empty(),
        "nothing was logged, so this proves nothing"
    );
    testing::holds_none_of(KEY.as_bytes(), &log, "the log");
}

/// A key that the owner replaced is gone, and none is kept for a provider that there is not.
#[tokio::test]
async fn provider_r19_has_one_key_and_no_other_is_kept() {
    let database = TestDatabase::new().await;
    let workspace = database.store().create_workspace("One").await.unwrap();
    let vault = Vault::for_test().unwrap();
    let mut work = database.store().begin(workspace).await.unwrap();
    let provider = add_provider(&mut work, "Mistral", true).await.unwrap();
    let keys = async |work: &mut Work| -> Vec<Uuid> {
        sqlx::query_scalar("select id from app.secrets where kind = 'provider_key'")
            .fetch_all(work.connection())
            .await
            .unwrap()
    };
    let key = Secret::new(KEY.to_owned());
    assert!(give_key(&mut work, &vault, provider, &key).await.unwrap());
    let first = keys(&mut work).await;
    assert!(give_key(&mut work, &vault, provider, &key).await.unwrap());
    let second = keys(&mut work).await;
    assert_eq!((first.len(), second.len()), (1, 1));
    assert_ne!(first, second);
    let nobody = ProviderId::from(Uuid::now_v7());
    assert!(!give_key(&mut work, &vault, nobody, &key).await.unwrap());
    assert_eq!(keys(&mut work).await, second);
}
