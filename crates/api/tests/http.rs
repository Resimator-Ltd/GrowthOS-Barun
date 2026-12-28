//! What every part of the api has in common.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use serde_json::json;

use common::Running;

#[tokio::test]
async fn health_answers_anyone() {
    let app = Running::new().await;
    let answer = app.ask("GET", "/api/v1/health", "", "").await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), Some("application/json"));
    assert_eq!(answer.body, json!({ "status": "ok" }));
}

#[tokio::test]
async fn an_error_says_what_happened_and_what_to_do() {
    let app = Running::new().await;
    for (method, path, status) in [
        ("GET", "/api/v1/nothing-here", 404),
        ("GET", "/", 404),
        ("DELETE", "/api/v1/health", 405),
    ] {
        let answer = app.ask(method, path, "", "").await;
        assert_eq!(answer.status, status, "{method} {path}");
        assert_eq!(
            answer.header("content-type"),
            Some("application/problem+json")
        );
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
    trybuild::TestCases::new().compile_fail("tests/compile-fail/route_without_a_guard.rs");
}

/// Here and not in `gate`, because the tests of a whole workspace share their features. This crate
/// has the gate as the program has it.
#[test]
fn r04_gate_types_an_approval_without_the_owner_does_not_compile() {
    trybuild::TestCases::new().compile_fail("tests/compile-fail/approval_without_the_owner.rs");
}
