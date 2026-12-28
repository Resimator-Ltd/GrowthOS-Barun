//! What Overview says beside the inbox.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use growthos_domain::gate::Permission;
use growthos_domain::{Currency, Money, WorkspaceId};
use growthos_runtime::records::{self, NewAgent, NewBusiness, NewTeam, Stage};
use serde_json::json;
use time::macros::datetime;

use common::Running;

#[tokio::test]
async fn overview_a_first_day() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let answer = app.ask("GET", "/api/v1/overview", &cookie, "").await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        answer.body,
        json!({ "businesses": 0, "agentsWorking": 0, "chief": null })
    );
}

#[tokio::test]
async fn overview_a_business_and_the_chief() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let zero = Money {
        cents: 0,
        currency: Currency::EUR,
    };
    let mut work = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    let business = NewBusiness {
        industry: None,
        name: "Invoice check",
        stage: Stage::Brief,
        running: records::Running::None,
        health: None,
    };
    records::add_business(&mut work, business).await.unwrap();
    let team = NewTeam {
        business: None,
        name: "Headquarters",
        budget: zero,
        health: None,
        note: None,
    };
    let team = records::add_team(&mut work, team).await.unwrap();
    let chief = NewAgent {
        team,
        name: "Victoria",
        role: "Chief",
        permission: Permission::Suggest,
        reports_to: None,
        checker: None,
        monthly_limit: zero,
    };
    records::add_agent(&mut work, chief, datetime!(2026-12-25 08:15 UTC))
        .await
        .unwrap();
    work.commit().await.unwrap();
    let answer = app.ask("GET", "/api/v1/overview", &cookie, "").await;
    assert_eq!(
        answer.body,
        json!({
            "businesses": 1,
            "agentsWorking": 1,
            "chief": { "name": "Victoria", "role": "Chief", "face": null },
        })
    );
}

#[tokio::test]
async fn overview_is_for_the_owner_only() {
    let app = Running::new().await;
    let answer = app.ask("GET", "/api/v1/overview", "", "").await;
    assert_eq!(answer.status, 401);
    assert_eq!(answer.body["type"], "not-signed-in");
}

#[tokio::test]
async fn r09_overview_nobody_works_after_a_stop_until_a_team_starts() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let zero = Money {
        cents: 0,
        currency: Currency::EUR,
    };
    let mut work = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    let mut teams = Vec::new();
    for name in ["Ads", "Sales"] {
        let team = NewTeam {
            business: None,
            name,
            budget: zero,
            health: None,
            note: None,
        };
        let team = records::add_team(&mut work, team).await.unwrap();
        let agent = NewAgent {
            team,
            name,
            role: "Seller",
            permission: Permission::Suggest,
            reports_to: None,
            checker: None,
            monthly_limit: zero,
        };
        records::add_agent(&mut work, agent, datetime!(2026-12-25 08:15 UTC))
            .await
            .unwrap();
        teams.push(uuid::Uuid::from(team));
    }
    work.commit().await.unwrap();
    let working = async || {
        let answer = app.ask("GET", "/api/v1/overview", &cookie, "").await;
        answer.body["agentsWorking"].clone()
    };
    assert_eq!(working().await, 2);
    let stop = r#"{"confirm":true}"#;
    let answer = app.ask("POST", "/api/v1/stop-all", &cookie, stop).await;
    assert_eq!(answer.status, 200);
    let start = json!({ "stoppedAt": answer.body["stoppedAt"] }).to_string();
    assert_eq!(working().await, 0);
    for (team, count) in teams.iter().zip([1, 2]) {
        let path = format!("/api/v1/teams/{team}/start");
        let answer = app.ask("POST", &path, &cookie, &start).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(working().await, count);
    }
}
