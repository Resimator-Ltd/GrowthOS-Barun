//! Signing in.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::time::Instant;

use growthos_domain::WorkspaceId;
use serde_json::json;
use time::Duration;

use common::{OWNER, Outbox, Running, STRANGER, ask, start, token_in};

#[tokio::test]
async fn auth_link_gives_every_address_the_same_answer() {
    let app = Running::new().await;
    let mut answers = Vec::new();
    for email in [OWNER, STRANGER] {
        let mut answer = app.ask_for_link(email).await;
        answer.headers.retain(|(name, _)| name != "date");
        assert_eq!(answer.status, 204);
        answers.push((answer.headers, answer.body));
    }
    assert_eq!(answers[0], answers[1]);
}

/// A slow mail service would tell a stranger which address is the right one, if the answer waited.
#[tokio::test]
async fn auth_link_takes_the_same_time_for_every_address() {
    let app = Running::with(Outbox {
        delay: std::time::Duration::from_secs(2),
        ..Outbox::default()
    })
    .await;
    for email in [STRANGER, OWNER] {
        let start = Instant::now();
        app.ask_for_link(email).await;
        assert!(start.elapsed().as_millis() < 1000, "{email} took longer");
    }
}

#[tokio::test]
async fn auth_link_goes_to_the_owner_and_nobody_else() {
    let app = Running::new().await;
    app.ask_for_link(STRANGER).await;
    app.ask_for_link("Owner@Example.com ").await;
    let mail = app.mail(1).await;
    assert_eq!(mail.to, OWNER);
    assert_eq!(mail.subject, "Your Growth OS sign-in link");
    let token = token_in(&mail);
    assert_eq!(
        mail.text,
        format!(
            "Open this link to sign in to Growth OS. It works for 15 minutes, once. If you did not ask for it, ignore this email.\n\nhttps://growthos.example/sign-in#{token}\n"
        )
    );
    assert_eq!(app.outbox.mails.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn auth_link_says_when_the_text_is_not_an_address() {
    let app = Running::new().await;
    let long = format!("{}@example.com", "a".repeat(250));
    for text in [
        "",
        "owner",
        "@example.com",
        "owner@",
        "owner@example",
        "a b@example.com",
        "a@b@example.com",
        "owner@example.com\r\nBcc: x@example.com",
        &long,
    ] {
        let answer = app.ask_for_link(text).await;
        assert_eq!(answer.status, 422, "{text:?}");
        assert_eq!(
            answer.body,
            json!({
                "type": "not-an-email-address",
                "title": "This is not an email address.",
                "action": "Check the spelling.",
            })
        );
    }
}

#[tokio::test]
async fn auth_link_is_the_same_when_the_mail_service_is_broken() {
    let app = Running::with(Outbox {
        broken: true,
        ..Outbox::default()
    })
    .await;
    assert_eq!(app.ask_for_link(OWNER).await.status, 204);
}

#[tokio::test]
async fn auth_link_opens_one_session_and_then_no_more() {
    let app = Running::new().await;
    let token = app.token(1).await;
    let first = app.open(&token).await;
    assert_eq!(first.status, 204);
    let cookie = first.header("set-cookie").unwrap();
    for part in [
        "HttpOnly",
        "Secure",
        "SameSite=Strict",
        "Path=/",
        "Max-Age=2592000",
    ] {
        assert!(
            cookie.split("; ").any(|found| found == part),
            "{part} in {cookie}"
        );
    }
    assert!(cookie.starts_with("__Host-session="), "{cookie}");

    let second = app.open(&token).await;
    assert_eq!(second.status, 410);
    assert_eq!(second.header("set-cookie"), None);
    assert_eq!(
        second.body,
        json!({
            "type": "link-no-longer-works",
            "title": "This link no longer works",
            "action": "A link works for 15 minutes, once.",
        })
    );
}

#[tokio::test]
async fn auth_link_used_twice_at_once_opens_one_session() {
    let app = Running::new().await;
    let token = app.token(1).await;
    let answers = tokio::join!(app.open(&token), app.open(&token), app.open(&token));
    let mut statuses = [answers.0.status, answers.1.status, answers.2.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [204, 410, 410]);
}

#[tokio::test]
async fn auth_link_works_for_15_minutes() {
    let app = Running::new().await;
    let token = app.token(1).await;
    app.clock.pass(Duration::minutes(15) - Duration::SECOND);
    assert_eq!(app.open(&token).await.status, 204);
    let token = app.token(2).await;
    app.clock.pass(Duration::minutes(15));
    assert_eq!(app.open(&token).await.status, 410);
}

#[tokio::test]
async fn auth_a_made_up_token_opens_nothing() {
    let app = Running::new().await;
    for token in ["", "0", &"0".repeat(64), &"é".repeat(32)] {
        assert_eq!(app.open(token).await.status, 410, "{token:?}");
    }
}

#[tokio::test]
async fn r19_auth_keeps_only_the_hash_of_a_link_and_a_session() {
    let app = Running::new().await;
    let token = app.token(1).await;
    let cookie = app.open(&token).await.cookie();
    let session = cookie.split_once('=').unwrap().1.to_owned();
    let mut work = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    // Postgres works out the hash by itself here, so the program is not checked against itself.
    let kept: (bool, bool) = sqlx::query_as(
        "select (select array_agg(token_hash) from app.sign_in_links) = array[sha256($1::bytea)],
                (select array_agg(token_hash) from app.sessions) = array[sha256($2::bytea)]",
    )
    .bind(token.as_bytes())
    .bind(session.as_bytes())
    .fetch_one(work.connection())
    .await
    .unwrap();
    assert_eq!(kept, (true, true));
}

/// Every address the api will ever have is in its document, so none can be forgotten here.
#[tokio::test]
async fn auth_is_asked_for_everywhere_but_health_and_sign_in() {
    let app = Running::new().await;
    let document = serde_json::to_value(growthos_api::document()).unwrap();
    let open = [
        ("get", "/api/v1/health"),
        ("post", "/api/v1/auth/link"),
        ("post", "/api/v1/auth/session"),
    ];
    let mut guarded = 0;
    for (path, methods) in document["paths"].as_object().unwrap() {
        for method in methods.as_object().unwrap().keys() {
            if open.contains(&(method.as_str(), path)) {
                continue;
            }
            guarded += 1;
            for cookie in [
                "",
                "__Host-session=",
                &format!("__Host-session={}", "0".repeat(64)),
            ] {
                let answer = app.ask(&method.to_uppercase(), path, cookie, "").await;
                assert_eq!(answer.status, 401, "{method} {path} with {cookie:?}");
                assert_eq!(answer.body["type"], "not-signed-in");
            }
        }
    }
    assert!(guarded >= 2, "nothing was checked");
}

#[tokio::test]
async fn auth_lets_the_owner_through() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let answer = app.settings(&cookie).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.body, json!({ "look": "day", "language": "en" }));
    // Another cookie in front does not hide it.
    assert_eq!(app.settings(&format!("a=b; {cookie}")).await.status, 200);
}

#[tokio::test]
async fn auth_ends_a_session_30_days_after_the_last_visit() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    for _ in 0..3 {
        app.clock.pass(Duration::days(29));
        let visit = app.settings(&cookie).await;
        assert_eq!(visit.status, 200);
        // The browser is told to keep the cookie longer as well.
        assert_eq!(visit.cookie(), cookie);
    }
    app.clock.pass(Duration::days(30));
    assert_eq!(app.settings(&cookie).await.status, 401);
}

#[tokio::test]
async fn auth_sign_out_ends_the_session_on_the_server() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let answer = app.ask("DELETE", "/api/v1/auth/session", &cookie, "").await;
    assert_eq!(answer.status, 204);
    assert!(answer.header("set-cookie").unwrap().contains("Max-Age=0"));
    assert_eq!(app.settings(&cookie).await.status, 401);
}

#[tokio::test]
async fn auth_limits_the_tries_the_same_way_for_every_address() {
    for email in [OWNER, STRANGER] {
        let app = Running::new().await;
        for _ in 0..10 {
            assert_eq!(app.ask_for_link(email).await.status, 204);
        }
        let refused = app.ask_for_link(email).await;
        assert_eq!(refused.status, 429);
        assert_eq!(
            refused.body,
            json!({
                "type": "too-many-tries",
                "title": "Too many tries.",
                "action": "Wait a few minutes, then try again.",
            })
        );
        assert_eq!(app.open("0").await.status, 429);
        app.clock.pass(Duration::minutes(15));
        assert_eq!(app.ask_for_link(email).await.status, 204);
    }
}

/// So that a stranger who knows the address cannot fill the owner's inbox.
#[tokio::test]
async fn auth_sends_at_most_five_links_in_15_minutes() {
    let app = Running::new().await;
    for _ in 0..8 {
        assert_eq!(app.ask_for_link(OWNER).await.status, 204);
    }
    let last = app.mail(5).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(app.outbox.mails.lock().unwrap().len(), 5);
    assert_eq!(app.open(&token_in(&last)).await.status, 204);
}

#[tokio::test]
async fn auth_a_request_that_cannot_be_read_is_a_problem_too() {
    let app = Running::new().await;
    for body in ["{", "[]", r#"{"email":1}"#, r#"{"other":"x"}"#] {
        let answer = app.ask("POST", "/api/v1/auth/link", "", body).await;
        assert_eq!(answer.status, 400, "{body}");
        assert_eq!(
            answer.header("content-type"),
            Some("application/problem+json")
        );
        assert_eq!(answer.body["type"], "unreadable-request");
    }
}

#[tokio::test]
async fn auth_follows_the_owner_to_a_new_address() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    // Starting again with the same address changes nothing.
    let same = start(&app.database, &app.clock, &app.outbox, OWNER).await;
    assert_eq!(
        ask(same, "GET", "/api/v1/settings", &cookie, "")
            .await
            .status,
        200
    );

    let moved = start(&app.database, &app.clock, &app.outbox, "new@example.com").await;
    assert_eq!(
        ask(moved, "GET", "/api/v1/settings", &cookie, "")
            .await
            .status,
        401
    );
    let body = json!({ "email": "new@example.com" }).to_string();
    ask(moved, "POST", "/api/v1/auth/link", "", &body).await;
    assert_eq!(app.mail(2).await.to, "new@example.com");
}
