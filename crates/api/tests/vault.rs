//! A key that the owner typed comes out of the vault only for the provider it is of (R-19).
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use growthos_connect::vault::{self, Of, Secret, Vault};
use growthos_domain::{ProviderId, WorkspaceId};
use growthos_runtime::example;
use growthos_store::{Store, testing};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use uuid::Uuid;

use common::Running;

/// Invented. No service knows it. With a sign in every few letters, so that a part of it is found nowhere else.
const KEY: &str = "Q7~vX!2m~Z9!kP~4t!Lw~8R!jH";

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

/// Fails when a part of one of them is in what was said.
fn holds_none_of(keys: &[Vec<u8>], said: &[u8], place: &str) {
    for key in keys {
        testing::holds_none_of(key, said, place);
    }
}

/// The whole answer as it came. The stream of events does not end by itself.
async fn ask(app: &Running, method: &str, path: &str, cookie: &str, body: &str) -> Vec<u8> {
    let mut connection = TcpStream::connect(app.address).await.unwrap();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\nCookie: {cookie}\r\n\
         Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    connection.write_all(request.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    let all = connection.read_to_end(&mut answer);
    let patience = Duration::from_secs(if path.ends_with("/events") { 1 } else { 20 });
    let over = tokio::time::timeout(patience, all).await;
    assert!(over.is_ok() || path.ends_with("/events"), "{path}");
    answer
}

/// Tells an error in every way in which it can be told.
fn told(error: &(impl std::error::Error + 'static)) -> String {
    tracing::error!(%error, "in words");
    tracing::error!(error = error as &dyn std::error::Error, "with its causes");
    tracing::error!(?error, "in full");
    format!("{error} {error:?}")
}

#[tokio::test]
async fn r19_a_stored_key_is_in_no_answer_and_in_no_log() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::TRACE)
        .with_ansi(false)
        .with_writer(|| Log)
        .init();
    let folder: PathBuf = std::env::temp_dir().join(format!("growthos-canary-{}", Uuid::now_v7()));
    fs::create_dir(&folder).unwrap();
    let (file, other_file) = (folder.join("master"), folder.join("other"));
    vault::new_key_file(&file).unwrap();
    vault::new_key_file(&other_file).unwrap();
    let vault = Vault::from_file(&file).unwrap();
    let first = fs::read_to_string(&file).unwrap();

    let app = Running::new().await;
    let cookie = app.sign_in().await;
    // As the program does it, because the store of the tests says nothing of what it asks the database.
    let store = &Store::connect(&app.database.url()).await.unwrap();
    let provider = Uuid::now_v7();
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    let data = include_str!("../../../seed/example.json");
    let now = growthos_domain::Clock::now(&*app.clock);
    assert!(example::add(&mut work, data, now).await.unwrap());
    sqlx::query("insert into app.providers (id, name, hosted_in_eu) values ($1, 'Mistral', true)")
        .bind(provider)
        .execute(work.connection())
        .await
        .unwrap();
    let of = Of::Provider(provider.into());
    let key = Secret::new(KEY.to_owned());
    let id = vault.store(&mut work, of, &key).await.unwrap();
    work.commit().await.unwrap();

    // Everything that can go wrong in the vault, one after the other.
    let mut said = String::new();
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    let somebody = Of::Provider(ProviderId::from(Uuid::now_v7()));
    let Err(closed) = vault.open(&mut work, id, somebody).await else {
        panic!("it opened for somebody else")
    };
    said += &told(&closed);
    let other = Vault::from_file(&other_file).unwrap();
    let wrong = other.store(&mut work, of, &key).await.unwrap_err();
    said += &told(&wrong);
    drop(work);
    // The database refuses, because there is no such workspace.
    let mut nowhere = store.begin(Uuid::now_v7().into()).await.unwrap();
    let refused = vault.store(&mut nowhere, of, &key).await.unwrap_err();
    assert!(matches!(refused, vault::Error::Store(_)));
    said += &told(&refused);
    drop(nowhere);
    let unused = vault::change_key(store, Uuid::now_v7().into(), &file).await;
    said += &told(&unused.unwrap_err());
    let checked = other.check(store, WorkspaceId::FIRST).await.unwrap_err();
    said += &told(&checked);
    let kept = vault::change_key(store, WorkspaceId::FIRST, &other_file).await;
    said += &told(&kept.unwrap_err());
    let in_the_way = folder.join("master.try");
    fs::create_dir(&in_the_way).unwrap();
    let fixed = vault::change_key(store, WorkspaceId::FIRST, &file).await;
    said += &told(&fixed.unwrap_err());
    fs::remove_dir(&in_the_way).unwrap();
    let held = fs::File::open(&folder).unwrap();
    held.lock().unwrap();
    let busy = vault::change_key(store, WorkspaceId::FIRST, &file).await;
    said += &told(&busy.unwrap_err());
    held.unlock().unwrap();
    fs::set_permissions(&other_file, fs::Permissions::from_mode(0o644)).unwrap();
    let Err(open) = Vault::from_file(&other_file) else {
        panic!("others may read it")
    };
    said += &told(&open);
    fs::set_permissions(&other_file, fs::Permissions::from_mode(0o600)).unwrap();
    // The key of the owner in the place of the master key.
    fs::write(&other_file, KEY).unwrap();
    let Err(none) = Vault::from_file(&other_file) else {
        panic!("it was taken for a master key")
    };
    said += &told(&none);
    vault::change_key(store, WorkspaceId::FIRST, &file)
        .await
        .unwrap();
    let second = fs::read_to_string(&file).unwrap();
    // It opens for its own provider, which is when most is in memory.
    let changed = Vault::from_file(&file).unwrap();
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    assert!(changed.open(&mut work, id, of).await.unwrap().is_some());
    drop(work);
    fs::remove_dir_all(&folder).unwrap();

    let bytes = |file: &str| -> Vec<u8> {
        let hex = file.trim_end().rsplit(':').next().unwrap();
        let byte = |at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
        (0..hex.len()).step_by(2).map(byte).collect()
    };
    let keys = [KEY.into(), bytes(&first), bytes(&second)];
    holds_none_of(&keys, said.as_bytes(), "an error");

    // Every address the api has, with the key where it does not belong as well.
    let document = serde_json::to_value(growthos_api::document()).unwrap();
    let mut calls: Vec<(String, String)> = Vec::new();
    for (path, methods) in document["paths"].as_object().unwrap() {
        for method in methods.as_object().unwrap().keys() {
            calls.push((method.to_uppercase(), path.clone()));
        }
    }
    // The end of the session comes last.
    calls.sort_by_key(|(method, path)| (path.contains("/auth/"), method != "GET"));
    let bodies = [
        String::new(),
        json!({ "key": KEY, "limitCents": KEY, "text": 1 }).to_string(),
        json!(KEY).to_string(),
        format!("{{ \"key\": {KEY}"),
    ];
    let mut answered = 0;
    for (method, path) in &calls {
        for place in [provider, id.into()] {
            let path: String = path
                .split('/')
                .map(|part| {
                    if part.starts_with('{') {
                        place.to_string()
                    } else {
                        part.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("/");
            let bodies = if method == "GET" {
                &bodies[..1]
            } else {
                &bodies
            };
            for body in bodies {
                let answer = ask(&app, method, &path, &cookie, body).await;
                assert!(answer.starts_with(b"HTTP/1.1 "), "{method} {path}");
                answered += usize::from(answer.starts_with(b"HTTP/1.1 200"));
                holds_none_of(&keys, &answer, &format!("the answer of {method} {path}"));
            }
        }
    }
    assert!(answered > 20, "only {answered} pages were really shown");

    let log = LOG.lock().unwrap().clone();
    let text = String::from_utf8_lossy(&log);
    // It listens to the vault and to the database.
    for heard in ["this is not the master key", "insert into app.secrets"] {
        assert!(text.contains(heard), "the log is not whole: {heard}");
    }
    holds_none_of(&keys, &log, "the log");

    // And the key is still there, for whom it belongs to.
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    let rows: Value =
        sqlx::query_scalar("select to_jsonb(count(*)) from app.secrets where id = $1")
            .bind(Uuid::from(id))
            .fetch_one(work.connection())
            .await
            .unwrap();
    assert_eq!(rows, 1);
}
