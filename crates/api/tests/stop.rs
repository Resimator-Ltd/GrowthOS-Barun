//! The emergency stop over HTTP.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, Currency, Money, TeamId, WorkspaceId};
use growthos_runtime::records::{self, NewAgent, NewTeam};
use serde_json::{Value, json};
use time::macros::datetime;
use uuid::Uuid;

use common::Running;

const CONFIRM: &str = r#"{"confirm":true}"#;

async fn team(app: &Running, name: &str) -> (TeamId, AgentId) {
    let nothing = Money {
        cents: 0,
        currency: Currency::EUR,
    };
    let store = app.database.store();
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    let new = NewTeam {
        business: None,
        name,
        budget: nothing,
    };
    let team = records::add_team(&mut work, new).await.unwrap();
    let new = NewAgent {
        team,
        name,
        role: "Seller",
        permission: Permission::Act,
        reports_to: None,
        checker: None,
        monthly_limit: nothing,
    };
    let now = datetime!(2026-12-25 10:15 UTC);
    let agent = records::add_agent(&mut work, new, now).await.unwrap();
    work.commit().await.unwrap();
    (team, agent)
}

fn is(stopped: u32, at: &Value, teams: &[(TeamId, &str, bool)]) -> Value {
    let teams: Vec<_> = teams
        .iter()
        .map(|(id, name, stopped)| json!({ "id": Uuid::from(*id), "name": name, "stopped": stopped }))
        .collect();
    json!({ "stopped": stopped, "of": 2, "stoppedAt": at, "teams": teams })
}

#[tokio::test]
async fn r09_the_owner_stops_everything_and_starts_one_team_at_a_time() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let (ads, _) = team(&app, "Ads").await;
    let (sales, _) = team(&app, "Sales").await;
    let none = Value::Null;
    let at = json!("2026-12-25T10:15:00Z");
    let get = async || app.ask("GET", "/api/v1/stop-all", &cookie, "").await;
    let both =
        |ads_stopped, sales_stopped| [(ads, "Ads", ads_stopped), (sales, "Sales", sales_stopped)];

    assert_eq!(get().await.body, is(0, &none, &both(false, false)));
    let answer = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body, is(2, &at, &both(true, true)));
    assert_eq!(get().await.body, answer.body);

    let start = async |team: TeamId| {
        let path = format!("/api/v1/teams/{}/start", Uuid::from(team));
        app.ask("POST", &path, &cookie, "").await
    };
    let answer = start(ads).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body, is(1, &at, &both(false, true)));
    assert_eq!(start(sales).await.body, is(0, &none, &both(false, false)));
}

/// An agent that is still at something has not stopped yet, and the page says so.
#[tokio::test]
async fn r09_an_agent_that_still_runs_something_is_not_counted_as_stopped() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let (_, _) = team(&app, "Ads").await;
    let (sales, bruno) = team(&app, "Sales").await;
    let store = app.database.store();
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    for state in ["running", "approved"] {
        sqlx::query(
            "insert into app.actions (id, agent_id, team_id, role, class, kind, payload,
                                      cost_cents, currency, reversible, idempotency_key, state,
                                      run_after, ran_at)
             values ($1, $2, $3, 'Seller', 'other', 'note', '{}', 0, 'EUR', true, $4, $4, now(),
                     case when $4 = 'running' then now() end)",
        )
        .bind(Uuid::now_v7())
        .bind(Uuid::from(bruno))
        .bind(Uuid::from(sales))
        .bind(state)
        .execute(work.connection())
        .await
        .unwrap();
    }
    work.commit().await.unwrap();
    let answer = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM).await;
    assert_eq!(answer.body["stopped"], 1);
    assert_eq!(answer.body["of"], 2);
    // What had not started is refused at once.
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    let states: Vec<String> = sqlx::query_scalar("select state from app.actions order by id")
        .fetch_all(work.connection())
        .await
        .unwrap();
    assert_eq!(states, ["running", "refused"]);
}

#[tokio::test]
async fn r09_only_the_owner_stops_and_starts() {
    let app = Running::new().await;
    let (ads, _) = team(&app, "Ads").await;
    let start = format!("/api/v1/teams/{}/start", Uuid::from(ads));
    for (method, path) in [
        ("GET", "/api/v1/stop-all"),
        ("POST", "/api/v1/stop-all"),
        ("POST", &start),
    ] {
        assert_eq!(app.ask(method, path, "", CONFIRM).await.status, 401);
    }
    let cookie = app.sign_in().await;
    // A stray request stops nothing.
    for body in [r#"{"confirm":false}"#, "{}", ""] {
        let answer = app.ask("POST", "/api/v1/stop-all", &cookie, body).await;
        assert_eq!(answer.status, 400, "{body}");
    }
    let answer = app.ask("GET", "/api/v1/stop-all", &cookie, "").await;
    assert_eq!(answer.body["stoppedAt"], Value::Null);
    for team in [Uuid::now_v7().to_string(), "ads".to_owned()] {
        let path = format!("/api/v1/teams/{team}/start");
        assert_eq!(app.ask("POST", &path, &cookie, "").await.status, 404);
    }
}
