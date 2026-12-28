//! What one visitor with bad intentions can take from everyone else.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use common::Running;

async fn say(app: &Running, text: &str) -> TcpStream {
    let mut connection = TcpStream::connect(app.address).await.unwrap();
    connection.write_all(text.as_bytes()).await.unwrap();
    connection
}

const START: &str =
    "POST /api/v1/auth/link HTTP/1.1\r\nHost: x\r\nContent-Type: application/json\r\n";

#[tokio::test]
async fn a_body_that_is_too_large_is_refused() {
    let app = Running::new().await;
    // Both are right in every other way, so only the size can make the difference.
    for (size, status) in [(1_000, 204), (20_000, 400)] {
        let body = format!("{:size$}", r#"{"email":"stranger@example.com"}"#);
        let answer = app.ask("POST", "/api/v1/auth/link", "", &body).await;
        assert_eq!(answer.status, status, "{size} bytes");
    }
}

#[tokio::test]
async fn a_body_that_never_comes_is_given_up() {
    let app = Running::new().await;
    let mut connection = say(&app, &format!("{START}Content-Length: 30\r\n\r\n{{")).await;
    let start = Instant::now();
    let mut answer = [0; 12];
    let read = timeout(Duration::from_secs(15), connection.read_exact(&mut answer)).await;
    read.expect("it does not wait for ever").unwrap();
    assert_eq!(&answer, b"HTTP/1.1 400");
    assert!(
        start.elapsed() > Duration::from_secs(3),
        "a slow line gets time"
    );
}

/// More silent visitors than the api takes. They are sent away, and the owner gets in.
#[tokio::test]
async fn silent_visitors_do_not_keep_the_api_from_answering() {
    let app = Running::new().await;
    let mut silent = Vec::new();
    for _ in 0..600 {
        silent.push(TcpStream::connect(app.address).await.unwrap());
    }
    let start = Instant::now();
    let answer = timeout(
        Duration::from_secs(25),
        app.ask("GET", "/api/v1/health", "", ""),
    );
    assert_eq!(answer.await.expect("an answer").status, 200);
    assert!(start.elapsed() < Duration::from_secs(20));
}
