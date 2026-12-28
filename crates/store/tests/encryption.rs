//! The way to a database on another machine is always encrypted, and to the right one.
#![allow(clippy::expect_used, clippy::panic)]

use std::time::Duration;

use growthos_store::{Error, Store};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, UnixListener};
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
        // Nothing that makes sense, which is no reason to stop with a crash.
        "postgres://name:canary-4711@localhost/growthos?host=",
        "postgres://name:canary-4711@localhost/growthos?host=db+x",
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

/// Whether the program calls the database at `address`, which hears `first_word`.
async fn is_called(address: &str, first_word: impl Future<Output = ()>) -> bool {
    let connecting = Store::connect(address);
    tokio::select! {
        () = first_word => true,
        _ = connecting => false,
        () = tokio::time::sleep(Duration::from_secs(4)) => false,
    }
}

#[tokio::test]
async fn a_database_on_this_machine_needs_no_encryption() {
    for address in [
        "postgres://name@127.0.0.1:PORT/growthos",
        "postgres://name@localhost:PORT/growthos",
        "postgres://name@LOCALHOST:PORT/growthos",
        "postgres://name@localhost:PORT/growthos?hostaddr=127.0.0.1",
        "postgres://name%2Fwith%40signs@localhost:PORT/growthos",
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let port = listener.local_addr().expect("its address").port();
        let first_word = async {
            let (mut caller, _) = listener.accept().await.expect("someone calls");
            caller.read_u8().await.expect("a word");
        };
        let address = address.replace("PORT", &port.to_string());
        assert!(is_called(&address, first_word).await, "{address}");
    }
}

#[tokio::test]
async fn a_socket_is_on_this_machine() {
    let folder = std::env::temp_dir().join(format!("growthos-{}", uuid::Uuid::now_v7().simple()));
    std::fs::create_dir(&folder).expect("a folder");
    let path = folder.to_str().expect("a plain name");
    let encoded = path.replace('/', "%2F");
    for address in [
        format!("postgres:///growthos?host={path}"),
        format!("postgres://name@{encoded}/growthos"),
        format!("postgres://name@localhost/growthos?host={path}"),
        format!("postgres://name@db.example/growthos?host={path}"),
    ] {
        let socket = folder.join(".s.PGSQL.5432");
        let listener = UnixListener::bind(&socket).expect("a socket");
        let first_word = async {
            let (mut caller, _) = listener.accept().await.expect("someone calls");
            caller.read_u8().await.expect("a word");
        };
        assert!(is_called(&address, first_word).await, "{address}");
        std::fs::remove_file(&socket).expect("it is gone");
    }
    std::fs::remove_dir(&folder).expect("it is empty");
}

#[tokio::test]
async fn a_database_elsewhere_with_a_checked_certificate_is_tried() {
    // No machine can have this name, so it ends there.
    let address = "postgres://name@db.invalid/growthos?sslmode=verify-full";
    let tried = Store::connect(address).await;
    assert!(matches!(tried, Err(Error::Database(_))), "{tried:?}");
}
