//! The emergency stop over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::time::Duration;

use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, Clock, Currency, Money, TeamId, WorkspaceId};
use growthos_runtime::records::{self, NewAgent, NewTeam};
use growthos_runtime::tasks::{self, NewTask};
use serde_json::{Value, json};
use sqlx::{Connection as _, PgConnection};
use time::macros::datetime;
use uuid::Uuid;

use common::{OWNER, Running, Stream, ask, start};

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
        note: None,
        health: None,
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

/// Starts what the stop of that moment holds.
fn starts(stopped_at: &Value) -> String {
    json!({ "stoppedAt": stopped_at }).to_string()
}

fn is(stopped: u32, at: &Value, teams: &[(TeamId, &str, bool)]) -> Value {
    let teams: Vec<_> = teams
        .iter()
        .map(|(id, name, stopped)| {
            json!({ "id": Uuid::from(*id), "name": name, "agents": 1, "stopped": stopped })
        })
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
        app.ask("POST", &path, &cookie, &starts(&at)).await
    };
    let answer = start(ads).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body, is(1, &at, &both(false, true)));
    assert_eq!(start(sales).await.body, is(0, &none, &both(false, false)));
}

#[tokio::test]
async fn r09_an_open_page_hears_that_a_team_started_again() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let (ads, _) = team(&app, "Ads").await;
    let stopped = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM).await;
    let mut stream = Stream::open(app.address, &cookie).await;
    let path = format!("/api/v1/teams/{}/start", Uuid::from(ads));
    let body = starts(&stopped.body["stoppedAt"]);
    let answer = app.ask("POST", &path, &cookie, &body).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(stream.event().await.unwrap().0, "stop.changed");
}

/// The start waited somewhere on its way, and meanwhile the owner stopped everything again.
#[tokio::test]
async fn r09_a_late_start_does_not_lift_a_newer_stop() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let (ads, _) = team(&app, "Ads").await;
    let path = format!("/api/v1/teams/{}/start", Uuid::from(ads));
    let stop = async || app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM).await;
    // A real clock never stands on a whole second, and the smallest step that is stored counts.
    app.clock.pass(time::Duration::microseconds(123_456));
    let old = stop().await.body["stoppedAt"].clone();
    app.clock.pass(time::Duration::MICROSECOND);
    let new = stop().await.body;
    for other in [&old, &json!("2999-01-01T00:00:00Z")] {
        let answer = app.ask("POST", &path, &cookie, &starts(other)).await;
        assert_eq!((answer.status, &answer.body), (200, &new));
    }
    assert_eq!(new["stopped"], 1);
    let answer = app
        .ask("POST", &path, &cookie, &starts(&new["stoppedAt"]))
        .await;
    assert_eq!(answer.body["stoppedAt"], Value::Null);
    // It has to say which stop it means.
    let no_time = r#"{"stoppedAt":"now"}"#;
    // It can be read, and it is no moment that a computer knows.
    let too_late = r#"{"stoppedAt":"9999-12-31T23:59:59-23:59"}"#;
    for body in ["", "{}", no_time, too_late] {
        assert_eq!(app.ask("POST", &path, &cookie, body).await.status, 400);
    }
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

/// Neither has an agent that is in the middle of a step, until that step is saved.
#[tokio::test]
async fn r09_an_agent_that_works_on_a_step_is_not_counted_as_stopped() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    let (_, ada) = team(&app, "Ads").await;
    let (_, bruno) = team(&app, "Sales").await;
    let store = app.database.store();
    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    sqlx::query("update app.agents set checker_id = $2 where id = $1")
        .bind(Uuid::from(bruno))
        .bind(Uuid::from(ada))
        .execute(work.connection())
        .await
        .unwrap();
    let new = NewTask {
        agent: bruno,
        business: None,
        kind: "fixing",
        title: "Fix the PDF import",
        why: "Three customers reported it.",
        steps: &[],
    };
    let now = datetime!(2026-12-25 10:15 UTC);
    let task = tasks::start(&mut work, new, now).await.unwrap();
    tasks::at_work(&mut work, task, 1, Some(bruno), app.clock.now())
        .await
        .unwrap();
    work.commit().await.unwrap();
    let answer = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM).await;
    assert_eq!(answer.body["stopped"], 1);

    let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
    tasks::at_work(&mut work, task, 1, None, app.clock.now())
        .await
        .unwrap();
    work.commit().await.unwrap();
    let answer = app.ask("GET", "/api/v1/stop-all", &cookie, "").await;
    assert_eq!(answer.body["stopped"], 2);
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
        let body = starts(&json!("2026-12-25T10:15:00Z"));
        assert_eq!(app.ask("POST", &path, &cookie, &body).await.status, 404);
    }
}

/// Nobody can say yet whether an agent is just starting something, so the page is not told that
/// anything stands still.
#[tokio::test]
async fn r09_no_agent_is_said_to_stand_still_before_that_is_sure() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    team(&app, "Ads").await;
    let store = app.database.store();
    let mut slow = store.begin(WorkspaceId::FIRST).await.unwrap();
    sqlx::query(
        "select pg_advisory_xact_lock_shared(
                  hashtextextended('stop ' || app.current_workspace(), 0))",
    )
    .execute(slow.connection())
    .await
    .unwrap();
    let answer = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["stopped"], 0);
    assert_eq!(answer.body["teams"][0]["stopped"], true);
    assert_eq!(answer.body["stoppedAt"], "2026-12-25T10:15:00Z");
    drop(slow);
    // It becomes sure by itself.
    for _ in 0..100 {
        let answer = app.ask("GET", "/api/v1/stop-all", &cookie, "").await;
        if answer.body["stopped"] == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("it never became sure");
}

/// The program before this one ended in the middle of a stop.
#[tokio::test]
async fn r09_a_new_start_of_the_program_finishes_the_stop() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    team(&app, "Ads").await;
    app.stop().await;
    let mut work = app
        .database
        .store()
        .begin(WorkspaceId::FIRST)
        .await
        .unwrap();
    let owner: Uuid = sqlx::query_scalar("select id from app.members")
        .fetch_one(work.connection())
        .await
        .unwrap();
    let now = datetime!(2026-12-25 10:15 UTC);
    growthos_gate::stop_all(&mut work, owner.into(), now)
        .await
        .unwrap();
    work.commit().await.unwrap();
    let address = start(&app.database, &app.clock, &app.outbox, OWNER).await;
    for _ in 0..100 {
        let answer = ask(address, "GET", "/api/v1/stop-all", &cookie, "").await;
        if answer.body["stopped"] == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("it never became sure");
}

/// The owner presses it and closes the page.
#[tokio::test]
async fn r09_the_stop_does_not_need_the_page() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    team(&app, "Ads").await;
    // Something holds the table, so the stop cannot be saved yet.
    let mut other = PgConnection::connect(&app.database.url()).await.unwrap();
    sqlx::raw_sql("begin; lock table app.stops in exclusive mode")
        .execute(&mut other)
        .await
        .unwrap();
    let ask = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM);
    let gone = tokio::time::timeout(Duration::from_millis(300), ask).await;
    assert!(gone.is_err(), "it was answered before the page was closed");
    sqlx::raw_sql("commit").execute(&mut other).await.unwrap();
    for _ in 0..50 {
        let answer = app.ask("GET", "/api/v1/stop-all", &cookie, "").await;
        if answer.body["stopped"] == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("nothing was stopped");
}

/// The page is closed while the server is not sure yet.
#[tokio::test]
async fn r09_a_stop_becomes_sure_without_the_page() {
    let app = Running::new().await;
    let cookie = app.sign_in().await;
    team(&app, "Ads").await;
    let store = app.database.store();
    let mut slow = store.begin(WorkspaceId::FIRST).await.unwrap();
    sqlx::query(
        "select pg_advisory_xact_lock_shared(
                  hashtextextended('stop ' || app.current_workspace(), 0))",
    )
    .execute(slow.connection())
    .await
    .unwrap();
    let ask = app.ask("POST", "/api/v1/stop-all", &cookie, CONFIRM);
    let gone = tokio::time::timeout(Duration::from_millis(500), ask).await;
    assert!(gone.is_err(), "it was answered before the page was closed");
    // Longer than all its first tries.
    tokio::time::sleep(Duration::from_millis(3500)).await;
    drop(slow);
    for _ in 0..100 {
        let answer = app.ask("GET", "/api/v1/stop-all", &cookie, "").await;
        if answer.body["stopped"] == 1 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("it never became sure");
}
