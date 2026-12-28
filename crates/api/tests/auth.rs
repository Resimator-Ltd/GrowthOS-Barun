//! Signing in.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use growthos_domain::WorkspaceId;
use serde_json::json;
use time::Duration;
use tokio::time::timeout;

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

/// What the server has to do for the owner alone, it does after the answer. Here neither the mail
/// service nor the database moves, so an answer that waited for either would never come.
#[tokio::test]
async fn auth_link_takes_the_same_time_for_every_address() {
    let app = Running::with(Outbox {
        delay: std::time::Duration::from_secs(60),
        ..Outbox::default()
    })
    .await;
    let mut blocked = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    sqlx::query("lock table app.workspaces, app.members, app.sign_in_links, app.sessions")
        .execute(blocked.connection())
        .await
        .unwrap();
    for email in [STRANGER, OWNER, STRANGER, OWNER] {
        let answer = timeout(std::time::Duration::from_secs(1), app.ask_for_link(email)).await;
        assert_eq!(answer.expect("an answer at once").status, 204, "{email}");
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
        "a..b@example.com",
        ".a@example.com",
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
    assert_eq!(
        answer.body,
        json!({ "look": "day", "language": "en", "email": "owner@example.com" })
    );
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

#[tokio::test]
async fn auth_sign_out_after_a_long_visit_does_not_give_the_cookie_back() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    app.clock.pass(Duration::hours(2));
    let answer = app.ask("DELETE", "/api/v1/auth/session", &cookie, "").await;
    let set: Vec<_> = answer
        .headers
        .iter()
        .filter(|(name, _)| name == "set-cookie")
        .collect();
    assert_eq!(set.len(), 1);
    assert!(set[0].1.contains("Max-Age=0"), "{set:?}");
}

#[tokio::test]
async fn auth_one_mail_that_fails_badly_does_not_stop_the_next() {
    let app = Running::with(Outbox {
        panics_once: true.into(),
        ..Outbox::default()
    })
    .await;
    app.ask_for_link(OWNER).await;
    app.ask_for_link(OWNER).await;
    assert_eq!(app.mail(1).await.to, OWNER);
}

#[tokio::test]
async fn auth_a_link_that_was_asked_for_is_sent_before_the_program_stops() {
    let app = Running::with(Outbox {
        delay: std::time::Duration::from_millis(500),
        ..Outbox::default()
    })
    .await;
    app.ask_for_link(OWNER).await;
    app.stop().await;
    assert_eq!(app.outbox.mails.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn auth_two_programs_can_start_at_once() {
    for _ in 0..10 {
        let database = growthos_store::testing::TestDatabase::new().await;
        let starts = (0..4).map(|_| tokio::spawn(common::server(&database, OWNER).into_prepared()));
        for start in starts.collect::<Vec<_>>() {
            start.await.unwrap().expect("it starts");
        }
        let mut work = database.store().begin(WorkspaceId::FIRST).await.unwrap();
        let owners: i64 = sqlx::query_scalar("select count(*) from app.members")
            .fetch_one(work.connection())
            .await
            .unwrap();
        assert_eq!(owners, 1);
    }
}

/// Using a link and changing the owner's address, at the same moment and many times over. No session
/// of the old address may be left, and neither may fail because of the other.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn auth_a_new_address_ends_a_session_that_starts_at_that_moment() {
    let app = Running::new().await;
    for round in 1..=60 {
        let old = format!("owner{round}@example.com");
        let new = format!("owner{}@example.com", round + 1);
        let prepare = |email: &str| common::server(&app.database, email).into_prepared();
        prepare(&old).await.unwrap();
        app.clock.pass(Duration::DAY);
        app.ask_for_link(&old).await;
        let token = token_in(&app.mail(round).await);

        let (opened, changed) = tokio::join!(app.open(&token), prepare(&new));
        changed.expect("the address changes");
        assert!([204, 410].contains(&opened.status), "{}", opened.body);
        if opened.status == 204 {
            assert_eq!(
                app.settings(&opened.cookie()).await.status,
                401,
                "round {round}"
            );
        }
    }
}

/// Behind a proxy every visitor comes from the same address. If they shared their tries, a stranger
/// could use them up and lock the owner out.
#[tokio::test]
async fn auth_a_stranger_cannot_use_up_the_tries_of_the_owner() {
    let app = Running::new().await;
    for _ in 0..10 {
        assert_eq!(
            app.ask_for_link_from(OWNER, "203.0.113.9").await.status,
            204
        );
    }
    assert_eq!(
        app.ask_for_link_from(OWNER, "203.0.113.9").await.status,
        429
    );
    assert_eq!(
        app.ask_for_link_from(OWNER, "198.51.100.7").await.status,
        204
    );
    // What the visitor wrote stands in front of what the proxy added, and does not count.
    let made_up = "198.51.100.8, 203.0.113.9";
    assert_eq!(app.ask_for_link_from(OWNER, made_up).await.status, 429);
    // Without a header, or with one that makes no sense, the proxy itself is the visitor.
    for _ in 0..10 {
        assert_eq!(
            app.ask_for_link_from(STRANGER, "nonsense").await.status,
            204
        );
    }
    assert_eq!(app.ask_for_link(STRANGER).await.status, 429);
}

#[tokio::test]
async fn auth_limits_the_tries_of_a_day() {
    let app = Running::new().await;
    for _ in 0..2 {
        for _ in 0..10 {
            assert_eq!(app.ask_for_link(STRANGER).await.status, 204);
        }
        app.clock.pass(Duration::minutes(15));
    }
    assert_eq!(app.ask_for_link(STRANGER).await.status, 429);
    app.clock.pass(Duration::days(1));
    assert_eq!(app.ask_for_link(STRANGER).await.status, 204);
}

#[tokio::test]
async fn auth_a_mail_that_was_not_sent_does_not_count() {
    let app = Running::with(Outbox {
        fails_first: 5.into(),
        ..Outbox::default()
    })
    .await;
    for _ in 0..6 {
        app.ask_for_link(OWNER).await;
    }
    assert_eq!(app.mail(1).await.to, OWNER);
}

/// A link that is asked for at the moment the owner's address changes must not go to the old one.
#[tokio::test]
async fn auth_no_link_goes_to_an_address_that_is_being_replaced() {
    let app = Running::new().await;
    let mut change = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    sqlx::query("update app.members set email = 'new@example.com'")
        .execute(change.connection())
        .await
        .unwrap();
    app.ask_for_link(OWNER).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    change.commit().await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert!(app.outbox.mails.lock().unwrap().is_empty());
}

#[tokio::test]
async fn auth_a_strange_cookie_of_another_site_does_not_sign_the_owner_out() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let beside = format!("other=\u{e9}\u{1f600}; {cookie}");
    assert_eq!(app.settings(&beside).await.status, 200);
}

#[tokio::test]
async fn auth_signing_in_again_ends_the_session_before_it() {
    let app = Running::new().await;
    let first = app.sign_in().await;
    let body = json!({ "token": app.token(2).await }).to_string();
    let second = app.ask("POST", "/api/v1/auth/session", &first, &body).await;
    assert_eq!(second.status, 204);
    assert_eq!(app.settings(&first).await.status, 401);
    assert_eq!(app.settings(&second.cookie()).await.status, 200);
}

/// The real program changes the address like this, and stopped at its start when Postgres found that
/// it and a link that was being made each waited for the other.
#[tokio::test]
async fn auth_a_new_address_and_an_old_link_do_not_wait_for_each_other() {
    let app = Running::new().await;
    app.token(1).await;
    app.clock.pass(Duration::DAY);
    let mut change = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    sqlx::query("update app.members set email = 'new@example.com'")
        .execute(change.connection())
        .await
        .unwrap();
    // There is an old link to clear away, and the owner is locked.
    app.ask_for_link(OWNER).await;
    // Postgres ends the one that finds the trouble, and looks for it after waiting a second. By now
    // the link has looked and found nothing, so it would be the start of the program that fails.
    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
    sqlx::query("delete from app.sign_in_links")
        .execute(change.connection())
        .await
        .expect("nobody else holds the links");
    change.commit().await.unwrap();
}
