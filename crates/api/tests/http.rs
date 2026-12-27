//! The api over a real connection, as the browser sees it.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::future::pending;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct Answer {
    status: u16,
    content_type: String,
    body: Value,
}

/// Starts the api and sends it one request.
async fn ask(method: &str, path: &str) -> Answer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(growthos_api::serve(listener, pending()));

    let mut connection = TcpStream::connect(address).await.unwrap();
    connection
        .write_all(
            format!("{method} {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .await
        .unwrap();
    let mut answer = String::new();
    connection.read_to_string(&mut answer).await.unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").expect("a head and a body");
    Answer {
        status: head.split(' ').nth(1).unwrap().parse().unwrap(),
        content_type: head
            .lines()
            .find_map(|line| line.strip_prefix("content-type: "))
            .unwrap_or_default()
            .to_owned(),
        body: serde_json::from_str(body).expect("the body is JSON"),
    }
}

#[tokio::test]
async fn health_answers_anyone() {
    let answer = ask("GET", "/api/v1/health").await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.content_type, "application/json");
    assert_eq!(answer.body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn an_error_says_what_happened_and_what_to_do() {
    for (method, path, status) in [
        ("GET", "/api/v1/nothing-here", 404),
        ("GET", "/", 404),
        ("DELETE", "/api/v1/health", 405),
    ] {
        let answer = ask(method, path).await;
        assert_eq!(answer.status, status, "{method} {path}");
        assert_eq!(answer.content_type, "application/problem+json");
        assert_eq!(
            answer.body,
            json!({
                "type": "not-found",
                "title": "There is nothing at this address",
                "action": "Check the address, then try again.",
            })
        );
    }
}

#[test]
fn a_route_without_a_guard_does_not_compile() {
    trybuild::TestCases::new().compile_fail("tests/compile-fail/*.rs");
}
