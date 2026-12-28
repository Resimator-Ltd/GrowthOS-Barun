//! The owner's own settings.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use serde_json::json;

use common::Running;

/// Who is signed in, for "This device" on the page.
const OWNER: &str = "owner@example.com";

#[tokio::test]
async fn settings_a_change_works_at_once_and_stays() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    for look in ["night", "auto", "day"] {
        let change = json!({ "look": look }).to_string();
        let answer = app.ask("PATCH", "/api/v1/settings", &cookie, &change).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(
            answer.body,
            json!({ "look": look, "language": "en", "email": OWNER })
        );
        assert_eq!(app.settings(&cookie).await.body, answer.body);
    }
}

#[tokio::test]
async fn settings_what_is_not_named_stays_as_it_is() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    app.ask("PATCH", "/api/v1/settings", &cookie, r#"{"look":"night"}"#)
        .await;
    for change in ["{}", r#"{"language":"en"}"#] {
        let answer = app.ask("PATCH", "/api/v1/settings", &cookie, change).await;
        assert_eq!(
            answer.body,
            json!({ "look": "night", "language": "en", "email": OWNER })
        );
    }
}

#[tokio::test]
async fn settings_a_change_that_makes_no_sense_changes_nothing() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    for change in [
        r#"{"look":"purple"}"#,
        r#"{"look":7}"#,
        r#"{"lok":"night"}"#,
        "[]",
    ] {
        let answer = app.ask("PATCH", "/api/v1/settings", &cookie, change).await;
        assert_eq!(answer.status, 400, "{change}");
    }
    assert_eq!(app.settings(&cookie).await.body["look"], "day");
}
