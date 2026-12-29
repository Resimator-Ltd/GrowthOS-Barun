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

    /// Changes the example with one statement and reads the chart.
    async fn after(statement: &str) -> Value {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        add_example(&app).await;
        let store = app.database.store();
        let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
        // The statements are those of this file.
        sqlx::query(sqlx::AssertSqlSafe(statement.to_owned()))
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        read(&app, &cookie).await
    }

    fn unit<'a>(chart: &'a Value, group: &str, name: &str) -> &'a Value {
        let units = chart[group].as_array().unwrap();
        units.iter().find(|unit| unit["name"] == name).unwrap()
    }

    #[tokio::test]
    async fn a_unit_does_not_say_one_name_when_they_report_to_several() {
        let chart = after(
            "update app.agents set reports_to = null where name in ('Erik', 'Clara', 'Martin')",
        )
        .await;
        let invoices = unit(&chart, "businesses", "Invoice check");
        assert_eq!(
            (&invoices["reportsTo"], &invoices["mixed"]),
            (&Value::Null, &json!(true))
        );
        // Everywhere else one name is enough, also where the manager reports to somebody else.
        let tables = unit(&chart, "businesses", "Table notes");
        assert_eq!(
            (&tables["reportsTo"], &tables["mixed"]),
            (&json!("Paolo"), &json!(false))
        );
    }

    #[tokio::test]
    async fn a_unit_whose_agents_all_report_to_the_owner_says_so() {
        let chart = after(
            "update app.agents set reports_to = null
              where name in ('Erik', 'Clara', 'Martin', 'Sofia')",
        )
        .await;
        let invoices = unit(&chart, "businesses", "Invoice check");
        assert_eq!(
            (&invoices["reportsTo"], &invoices["mixed"]),
            (&Value::Null, &json!(false))
        );
    }

    #[tokio::test]
    async fn two_who_report_to_each_other_are_both_shown() {
        let chart = after(
            "update app.agents set reports_to = (select id from app.agents where name = 'Leo')
              where name = 'Rosa'",
        )
        .await;
        let routes = unit(&chart, "businesses", "Route day");
        assert_eq!(names(&routes["agents"]), ["Rosa", "Leo"]);
        assert_eq!(routes["mixed"], true);
    }

    #[tokio::test]
    async fn a_team_with_two_levels_names_neither_of_them() {
        let chart = after(
            "update app.agents set reports_to = (select id from app.agents where name = 'Lena')
              where name in ('Tomas', 'Mei')",
        )
        .await;
        // Lena herself reports to Paolo.
        let tables = unit(&chart, "businesses", "Table notes");
        assert_eq!(
            (&tables["reportsTo"], &tables["mixed"]),
            (&Value::Null, &json!(true))
        );
    }

    #[tokio::test]
    async fn a_leader_who_reports_into_the_own_team_is_not_named_alone() {
        let chart = after(
            "update app.agents set reports_to = (select id from app.agents where name = 'Erik')
              where name = 'Maya'",
        )
        .await;
        assert_eq!(unit(&chart, "businesses", "Invoice check")["mixed"], true);
    }

    #[tokio::test]
    async fn a_business_stays_when_its_only_agent_is_an_auditor() {
        let chart =
            after("update app.agents set role = 'Checker', reports_to = null where name = 'Alice'")
                .await;
        assert_eq!(chart["businesses"].as_array().unwrap().len(), 11);
        assert_eq!(chart["agents"], 36);
        assert_eq!(names(&chart["auditors"]), ["Iris", "Otto", "Vera", "Alice"]);
        assert_eq!(unit(&chart, "businesses", "Care rota")["agents"], json!([]));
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
