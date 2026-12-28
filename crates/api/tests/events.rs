//! The stream that tells an open page what changed.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use common::{Outbox, Running, Stream};
use growthos_domain::WorkspaceId;
use growthos_store::events::{self, Event};
use serde_json::json;
use uuid::Uuid;

const STOP: &str = r#"{"confirm":true}"#;

async fn press_stop(app: &Running, cookie: &str) {
    let answer = app.ask("POST", "/api/v1/stop-all", cookie, STOP).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
}

#[tokio::test]
async fn events_are_only_for_the_owner() {
    let app = Running::new().await;
    let answer = app.ask("GET", "/api/v1/events", "", "").await;
    assert_eq!(answer.status, 401);
    assert_eq!(answer.body["type"], "not-signed-in");
    let cookie = app.sign_in().await;
    let stream = Stream::open(app.address, &cookie).await;
    assert!(stream.head.starts_with("HTTP/1.1 200"), "{}", stream.head);
    let head = stream.head.to_lowercase();
    assert!(head.contains("content-type: text/event-stream"), "{head}");
}

#[tokio::test]
async fn events_reach_every_open_page_when_everything_stops() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut one = Stream::open(app.address, &cookie).await;
    let mut other = Stream::open(app.address, &cookie).await;
    press_stop(&app, &cookie).await;
    for page in [&mut one, &mut other] {
        let changed = ("stop.changed".to_owned(), json!({}));
        assert_eq!(page.event().await, Some(changed));
    }
}

/// The worker is another program than the api, and there may be two of the api for a moment.
#[tokio::test]
async fn events_come_from_another_program() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let other = common::start(
        &app.database,
        &app.clock,
        &std::sync::Arc::new(Outbox::default()),
        common::OWNER,
    )
    .await;
    let mut stream = Stream::open(other, &cookie).await;
    press_stop(&app, &cookie).await;
    assert_eq!(stream.event().await.unwrap().0, "stop.changed");
}

#[tokio::test]
async fn d7_events_of_another_workspace_are_not_told() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let store = app.database.store();
    let other = store.create_workspace("Other").await.unwrap();
    let mine = Uuid::now_v7();
    for (workspace, id) in [(other, Uuid::now_v7()), (WorkspaceId::FIRST, mine)] {
        let mut work = store.begin(workspace).await.unwrap();
        events::tell(&mut work, Event::QuestionCreated(id.into()))
            .await
            .unwrap();
        work.commit().await.unwrap();
    }
    assert_eq!(stream.event().await.unwrap().1, json!({ "id": mine }));
}

#[tokio::test]
async fn events_end_with_the_session() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let out = app.ask("DELETE", "/api/v1/auth/session", &cookie, "").await;
    assert_eq!(out.status, 204);
    assert!(stream.is_over().await);
}

#[tokio::test]
async fn events_end_when_the_session_is_too_old() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    // The first beat comes at once, while the session still lasts.
    assert!(stream.until("\n\n").await.is_some());
    app.clock.pass(time::Duration::days(31));
    assert!(stream.is_over().await);
}

/// The api closes a connection on which nothing goes out for 15 seconds, and so do many proxies.
#[tokio::test]
async fn events_say_something_when_nothing_happens() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let begun = std::time::Instant::now();
    while begun.elapsed() < std::time::Duration::from_secs(17) {
        assert!(stream.until("\n\n").await.is_some(), "it was closed");
    }
    press_stop(&app, &cookie).await;
    assert_eq!(stream.event().await.unwrap().0, "stop.changed");
}

/// What happened while nobody listened is lost, so the page has to ask again. It does that when it
/// opens the stream again.
#[tokio::test]
async fn events_end_when_some_may_be_lost_and_can_be_opened_again() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let mut work = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    // As its owner, who may end the others.
    sqlx::query("reset role")
        .execute(work.connection())
        .await
        .unwrap();
    let ended: Vec<bool> = sqlx::query_scalar(
        "select pg_terminate_backend(pid) from pg_stat_activity
          where datname = current_database() and query ilike 'listen %'",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    assert_eq!(ended, [true]);
    drop(work);
    assert!(stream.is_over().await);

    let mut again = Stream::open(app.address, &cookie).await;
    assert!(again.head.starts_with("HTTP/1.1 200"), "{}", again.head);
    press_stop(&app, &cookie).await;
    assert_eq!(again.event().await.unwrap().0, "stop.changed");
}

/// A page that reads too slowly may lose some. It must not go on as if it had heard them all.
#[tokio::test]
async fn events_that_come_too_fast_are_all_told_or_the_stream_ends() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let ids: Vec<Uuid> = (0..3000).map(|_| Uuid::now_v7()).collect();
    let mut work = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    for id in &ids {
        events::tell(&mut work, Event::QuestionCreated((*id).into()))
            .await
            .unwrap();
    }
    work.commit().await.unwrap();
    for id in ids {
        match stream.event().await {
            Some((_, told)) => assert_eq!(told, json!({ "id": id })),
            None => return,
        }
    }
}

#[tokio::test]
async fn events_do_not_hold_up_the_end_of_the_program() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let begun = std::time::Instant::now();
    app.stop().await;
    assert!(begun.elapsed() < std::time::Duration::from_secs(2));
    assert!(stream.is_over().await);
}
