//! The company chart over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one chart` finds them.
mod chart {
    use growthos_domain::WorkspaceId;
    use growthos_runtime::example;
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::common::Running;

    async fn read(app: &Running, cookie: &str) -> Value {
        let answer = app.ask("GET", "/api/v1/agents/chart", cookie, "").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        answer.body
    }

    async fn add_example(app: &Running) {
        let mut work = app
            .database
            .store()
            .begin(WorkspaceId::FIRST)
            .await
            .unwrap();
        let file = include_str!("../../../seed/example.json");
        let now = growthos_domain::Clock::now(&*app.clock);
        assert!(example::add(&mut work, file, now).await.unwrap());
        work.commit().await.unwrap();
    }

    fn names(agents: &Value) -> Vec<&str> {
        let agents = agents.as_array().unwrap().iter();
        agents
            .map(|agent| agent["name"].as_str().unwrap())
            .collect()
    }

    /// Each unit with to whom it reports, and how many are in it.
    fn units(units: &Value) -> Vec<(&str, Option<&str>, usize)> {
        let units = units.as_array().unwrap().iter();
        units
            .map(|unit| {
                let name = unit["name"].as_str().unwrap();
                (
                    name,
                    unit["reportsTo"].as_str(),
                    names(&unit["agents"]).len(),
                )
            })
            .collect()
    }

    #[tokio::test]
    async fn the_chart_has_everybody_once() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        add_example(&app).await;
        let chart = read(&app, &cookie).await;
        assert_eq!(chart["agents"], 36);
        assert_eq!(names(&chart["headquarters"]), ["Victoria", "Noah"]);
        // They are in the team of headquarters, and stand apart (R-10).
        assert_eq!(names(&chart["auditors"]), ["Iris", "Otto", "Vera"]);
        for auditor in chart["auditors"].as_array().unwrap() {
            assert_eq!(auditor["reportsTo"], Value::Null);
        }
        assert_eq!(
            units(&chart["shared"]),
            [
                ("Idea factory", Some("Victoria"), 4),
                ("R&D lab", Some("Victoria"), 3),
                ("Trading, on paper", Some("Noah"), 3),
                ("Memory", Some("Victoria"), 2),
            ]
        );
        assert_eq!(
            units(&chart["businesses"]),
            [
                // Maya herself reports to the owner.
                ("Invoice check", Some("Maya"), 5),
                ("Table notes", Some("Paolo"), 4),
                ("Route day", Some("Rosa"), 2),
                ("Late payments", None, 1),
                ("Quote maker", None, 1),
                ("Clinic reminders", None, 1),
                ("Shift swap", None, 1),
                ("Expense notes", Some("Victoria"), 1),
                ("Stock count", Some("Victoria"), 1),
                ("Job photos", Some("Victoria"), 1),
                ("Care rota", Some("Victoria"), 1),
            ]
        );
        let clara = &chart["businesses"][0]["agents"][2];
        assert!(clara["id"].as_str().unwrap().parse::<Uuid>().is_ok());
        assert_eq!(
            (
                &clara["name"],
                &clara["role"],
                &clara["reportsTo"],
                &clara["face"]
            ),
            (
                &json!("Clara"),
                &json!("Ads manager"),
                &json!("Maya"),
                &Value::Null
            )
        );
    }

    #[tokio::test]
    async fn a_dropped_business_is_not_in_the_chart() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        add_example(&app).await;
        let mut work = app
            .database
            .store()
            .begin(WorkspaceId::FIRST)
            .await
            .unwrap();
        sqlx::query("update app.businesses set dropped_at = now() where name = 'Invoice check'")
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        let chart = read(&app, &cookie).await;
        assert_eq!(chart["agents"], 31);
        assert_eq!(units(&chart["businesses"])[0].0, "Table notes");
    }

    #[tokio::test]
    async fn an_empty_company_has_an_empty_chart() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        assert_eq!(
            read(&app, &cookie).await,
            json!({ "agents": 0, "headquarters": [], "auditors": [], "shared": [], "businesses": [] })
        );
        let stranger = app.ask("GET", "/api/v1/agents/chart", "", "").await;
        assert_eq!(stranger.status, 401);
    }
}
