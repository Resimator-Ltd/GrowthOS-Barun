//! The way to a database on another machine is always encrypted, and to the right one.
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use growthos_store::{Error, Store};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::timeout;

#[tokio::test]
async fn r19_a_database_elsewhere_is_refused_without_a_checked_certificate() {
    for address in [
        "postgres://name:canary-4711@db.example/growthos",
        "postgres://name:canary-4711@db.example/growthos?sslmode=disable",
        "postgres://name:canary-4711@db.example/growthos?sslmode=prefer",
        // Encrypted, but to whoever answers.
        "postgres://name:canary-4711@db.example/growthos?sslmode=require",
        "postgres://name:canary-4711@db.example/growthos?sslmode=verify-ca",
        "postgres://name:canary-4711@203.0.113.7/growthos",
        "postgres://name:canary-4711@10.0.0.5/growthos",
        "postgres://name:canary-4711@[2001:db8::7]/growthos",
        // Says that it is here and goes elsewhere.
        "postgres://name:canary-4711@localhost/growthos?host=db.example",
        "postgres://name:canary-4711@localhost/growthos?hostaddr=203.0.113.7",
        "postgres://name:canary-4711@localhost.db.example/growthos",
    ] {
        let refused = timeout(Duration::from_secs(1), Store::connect(address)).await;
        let Ok(Err(error)) = refused else {
            panic!("{address} was tried");
        };
        assert!(matches!(error, Error::Unprotected), "{address}: {error}");
        assert!(!error.to_string().contains("canary"));
    }
}

#[tokio::test]
async fn r19_nothing_is_said_to_a_database_that_will_not_encrypt() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
    let port = listener.local_addr().expect("its address").port();
    let database = tokio::spawn(async move {
        let mut said = Vec::new();
        let (mut caller, _) = listener.accept().await.expect("someone calls");
        let mut question = [0; 8];
        caller.read_exact(&mut question).await.expect("a question");
        caller.write_all(b"N").await.expect("the answer is no");
        let _ = caller.read_to_end(&mut said).await;
        (question, said)
    });
    let address =
        format!("postgres://name:canary-4711@127.0.0.1:{port}/growthos?sslmode=verify-full");
    let connecting = tokio::spawn(async move { Store::connect(&address).await });
    let (question, said) = timeout(Duration::from_secs(4), database)
        .await
        .expect("it hangs up")
        .expect("the database ran");
    // 80877103 is how Postgres is asked for encryption.
    assert_eq!(question, [0, 0, 0, 8, 4, 210, 22, 47]);
    assert!(said.is_empty(), "it said more: {said:?}");
    connecting.abort();
}
