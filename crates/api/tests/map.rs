//! The map as a list, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one map_screen` finds them.
mod map_screen {
    use growthos_domain::{AgentId, BusinessId, Clock, TaskId, WorkspaceId};
    use growthos_runtime::tasks::{self, NewStep, NewTask};
    use growthos_runtime::{example, run};
    use growthos_store::Work;
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::common::Running;

    struct Desk {
        app: Running,
        cookie: String,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            Self { app, cookie }
        }

        async fn with_example() -> Self {
            let desk = Self::new().await;
            let mut work = desk.begin().await;
            let file = include_str!("../../../seed/example.json");
            assert!(
                example::add(&mut work, file, desk.app.clock.now())
                    .await
                    .unwrap()
            );
            work.commit().await.unwrap();
            desk
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn run(&self, statement: &str) {
            let mut work = self.begin().await;
            // The statements are those of this file.
            sqlx::query(sqlx::AssertSqlSafe(statement.to_owned()))
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn map(&self) -> Value {
            let answer = self.app.ask("GET", "/api/v1/map", &self.cookie, "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        /// Gives an agent a task of its business, and sets it to work.
        async fn sets_to_work(&self, name: &str, title: &str) -> TaskId {
            let mut work = self.begin().await;
            let (agent, business): (Uuid, Uuid) = sqlx::query_as(
                "select a.id, t.business_id from app.agents a join app.teams t on t.id = a.team_id
                  where a.name = $1",
            )
            .bind(name)
            .fetch_one(work.connection())
            .await
            .unwrap();
            // Somebody has to check it.
            sqlx::query(
                "update app.agents set checker_id = (select id from app.agents where name = 'Maya')
                  where id = $1",
            )
            .bind(agent)
            .execute(work.connection())
            .await
            .unwrap();
            let (agent, now) = (AgentId::from(agent), self.app.clock.now());
            let new = NewTask {
                agent,
                business: Some(BusinessId::from(business)),
                kind: "fixing",
                title,
                why: "It is the next thing to do.",
                steps: &[NewStep {
                    text: "Do it",
                    who: name,
                }],
            };
            let task = run::start(&mut work, new, now).await.unwrap();
            tasks::at_work(&mut work, task, 1, Some(agent), now)
                .await
                .unwrap();
            work.commit().await.unwrap();
            task
        }
    }

    fn names(all: &Value) -> Vec<&str> {
        let all = all.as_array().unwrap().iter();
        all.map(|one| one["name"].as_str().unwrap()).collect()
    }

    #[tokio::test]
    async fn every_business_is_in_one_place_the_one_that_needs_most_first() {
        let map = Desk::with_example().await.map().await;
        assert_eq!(
            (&map["agents"], &map["businesses"]),
            (&json!(36), &json!(11))
        );
        assert_eq!(
            names(&map["production"]),
            [
                "Route day",
                "Care rota",
                "Expense notes",
                "Job photos",
                "Shift swap",
                "Stock count"
            ]
        );
        assert_eq!(
            names(&map["industries"]),
            [
                "Finance tech",
                "Health tech",
                "Home services tech",
                "Restaurant & hospitality tech"
            ]
        );
        assert_eq!(
            names(&map["industries"][0]["businesses"]),
            ["Invoice check", "Late payments"]
        );
        assert_eq!(map["others"], json!([]));
        let route = &map["production"][0];
        assert!(route["id"].as_str().unwrap().parse::<Uuid>().is_ok());
        assert_eq!(
            (
                &route["health"],
                &route["stage"],
                &route["running"],
                &route["agents"],
                &route["teams"],
                &route["line"],
            ),
            (
                &json!("Act"),
                &json!("Validating"),
                &json!("none"),
                &json!(2),
                &json!(1),
                &Value::Null
            )
        );
        assert_eq!(map["industries"][0]["businesses"][0]["running"], "fully");
        assert_eq!(
            map["headquarters"],
            json!({ "agents": 5, "questions": 0, "chief": { "name": "Victoria", "role": "Chief" } })
        );
    }

    #[tokio::test]
    async fn the_questions_stand_on_their_business_and_beside_the_map() {
        let desk = Desk::with_example().await;
        let map = desk.map().await;
        let inbox = desk
            .app
            .ask("GET", "/api/v1/questions", &desk.cookie, "")
            .await;
        let open = inbox.body["open"].as_array().unwrap();
        let decisions = map["decisions"].as_array().unwrap();
        assert_eq!(decisions.len(), open.len());
        for one in open {
            let shown = decisions
                .iter()
                .find(|shown| shown["id"] == one["id"])
                .unwrap();
            assert_eq!(
                (&shown["question"], &shown["about"]),
                (&one["question"], &one["about"]["name"])
            );
        }
        let budget = "Raise the ad budget from €450 to €600?";
        let budget = decisions.iter().find(|one| one["question"] == budget);
        let invoices = &map["industries"][0]["businesses"][0];
        assert_eq!(budget.unwrap()["business"], invoices["id"]);
        // What a shared team asks is about no business.
        let shared = decisions.iter().filter(|one| one["business"].is_null());
        let about: Vec<_> = shared.map(|one| &one["about"]).collect();
        assert_eq!(about, ["Trading, on paper", "Idea factory"]);
        assert_eq!(
            (&invoices["name"], &invoices["questions"]),
            (&json!("Invoice check"), &json!(1))
        );
        assert_eq!(map["industries"][0]["businesses"][1]["questions"], 0);
    }

    #[tokio::test]
    async fn a_question_that_was_answered_or_ran_out_no_longer_waits() {
        let desk = Desk::with_example().await;
        let map = desk.map().await;
        let all = map["decisions"].as_array().unwrap();
        assert_eq!(all.len(), 4);
        let find = |map: &Value, about: &str| {
            let all = map["decisions"].as_array().unwrap();
            let one = all.iter().find(|one| one["about"] == about);
            one.map(|one| one["id"].as_str().unwrap().to_owned())
        };
        let id = find(&map, "Shift swap").unwrap();
        let path = format!("/api/v1/questions/{id}/answer");
        let answer = desk
            .app
            .ask("POST", &path, &desk.cookie, r#"{"choice":"no"}"#)
            .await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let after = desk.map().await;
        assert_eq!(after["decisions"].as_array().unwrap().len(), 3);
        assert_eq!(find(&after, "Shift swap"), None);

        // Nobody answers the others, and one of them has its end at noon.
        desk.app.clock.pass(time::Duration::hours(2));
        let inbox = desk
            .app
            .ask("GET", "/api/v1/questions", &desk.cookie, "")
            .await;
        let open = inbox.body["open"].as_array().unwrap().len();
        assert_eq!(open, 2);
        let later = desk.map().await;
        assert_eq!(later["decisions"].as_array().unwrap().len(), open);
    }

    #[tokio::test]
    async fn a_question_about_headquarters_or_a_dropped_business_still_waits() {
        let desk = Desk::with_example().await;
        // Headquarters is where the Chief is, and one question comes from this team.
        desk.run(
            "update app.agents set team_id = (select id from app.teams where name = 'Idea factory')
              where name = 'Victoria'",
        )
        .await;
        desk.run("update app.businesses set dropped_at = now() where name = 'Invoice check'")
            .await;
        let map = desk.map().await;
        assert_eq!(map["headquarters"]["questions"], 1);
        // The inbox has all of them too.
        assert_eq!(map["decisions"].as_array().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn it_says_how_many_work_after_a_stop_and_when_one_is_paused() {
        let desk = Desk::with_example().await;
        let invoices = |map: &Value| {
            let one = &map["industries"][0]["businesses"][0];
            (one["agents"].clone(), one["working"].clone())
        };
        assert_eq!(invoices(&desk.map().await), (json!(5), json!(5)));
        desk.run("update app.agents set state = 'paused', paused_at = now() where name = 'Clara'")
            .await;
        let map = desk.map().await;
        assert_eq!(invoices(&map), (json!(5), json!(4)));
        assert_eq!((&map["agents"], &map["working"]), (&json!(36), &json!(35)));

        let stop = r#"{"confirm":true}"#;
        let answer = desk
            .app
            .ask("POST", "/api/v1/stop-all", &desk.cookie, stop)
            .await;
        assert!(answer.status < 300, "{}", answer.body);
        let map = desk.map().await;
        assert_eq!(invoices(&map), (json!(5), json!(0)));
        assert_eq!(map["working"], 0);
    }

    #[tokio::test]
    async fn whoever_finishes_a_step_after_a_stop_still_works_as_in_settings() {
        let desk = Desk::with_example().await;
        let task = desk.sets_to_work("Clara", "Test a new headline").await;
        desk.sets_to_work("Erik", "Fix the import").await;
        // A pause lets the step end too.
        desk.run("update app.agents set state = 'paused', paused_at = now() where name = 'Erik'")
            .await;
        assert_eq!(desk.map().await["working"], 36);
        let stop = r#"{"confirm":true}"#;
        let answer = desk
            .app
            .ask("POST", "/api/v1/stop-all", &desk.cookie, stop)
            .await;
        assert!(answer.status < 300, "{}", answer.body);
        assert_eq!(desk.map().await["working"], 2);
        let settings = desk
            .app
            .ask("GET", "/api/v1/stop-all", &desk.cookie, "")
            .await;
        assert_eq!(settings.body["stopped"], 34);

        let mut work = desk.begin().await;
        tasks::at_work(&mut work, task, 1, None, desk.app.clock.now())
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.map().await["working"], 1);
    }

    #[tokio::test]
    async fn it_says_who_is_at_which_task_now() {
        let desk = Desk::with_example().await;
        assert_eq!(desk.map().await["now"], json!([]));
        let task = desk.sets_to_work("Clara", "Test a new headline").await;
        let now = desk.map().await["now"].clone();
        assert_eq!(now.as_array().unwrap().len(), 1);
        let clara = &now[0];
        assert_eq!(
            (&clara["name"], &clara["role"], &clara["business"]["name"]),
            (
                &json!("Clara"),
                &json!("Ads manager"),
                &json!("Invoice check")
            )
        );
        assert_eq!(clara["title"], "Test a new headline");
        // Her page of the map finds it by the id, because two businesses can have one name.
        let map = desk.map().await;
        let invoices = &map["industries"][0]["businesses"][0];
        assert_eq!(clara["business"]["id"], invoices["id"]);
        assert_eq!(clara["since"], "2026-12-25T10:15:00Z");

        // Between two turns nobody is at it.
        let mut work = desk.begin().await;
        tasks::at_work(&mut work, task, 1, None, desk.app.clock.now())
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.map().await["now"], json!([]));
    }

    #[tokio::test]
    async fn one_to_watch_comes_before_a_good_one_and_every_team_counts() {
        let desk = Desk::with_example().await;
        desk.run("update app.businesses set health = 'watch' where name = 'Stock count'")
            .await;
        desk.run(
            "update app.teams set business_id = (select id from app.businesses where name = 'Stock count')
              where name = 'Care rota'",
        )
        .await;
        let map = desk.map().await;
        assert_eq!(
            names(&map["production"])[..3],
            ["Route day", "Stock count", "Care rota"]
        );
        let stock = &map["production"][1];
        assert_eq!((&stock["teams"], &stock["agents"]), (&json!(2), &json!(2)));
        let rota = &map["production"][2];
        assert_eq!((&rota["teams"], &rota["agents"]), (&json!(0), &json!(0)));
    }

    #[tokio::test]
    async fn a_dropped_business_is_not_on_the_map_with_all_that_is_in_it() {
        let desk = Desk::with_example().await;
        desk.sets_to_work("Clara", "Test a new headline").await;
        desk.run("update app.businesses set dropped_at = now() where name = 'Invoice check'")
            .await;
        let map = desk.map().await;
        assert_eq!(
            (&map["agents"], &map["businesses"]),
            (&json!(31), &json!(10))
        );
        assert_eq!(
            names(&map["industries"][0]["businesses"]),
            ["Late payments"]
        );
        assert_eq!(map["now"], json!([]));

        // An industry without a business is no place.
        desk.run("update app.businesses set dropped_at = now() where name = 'Late payments'")
            .await;
        assert_eq!(names(&desk.map().await["industries"])[0], "Health tech");
    }

    #[tokio::test]
    async fn nothing_is_made_up_about_a_business_that_nobody_measured() {
        let desk = Desk::with_example().await;
        desk.run(
            "update app.businesses set health = null, industry_id = null, summary = 'Reminds those who pay late'
              where name = 'Late payments'",
        )
        .await;
        let map = desk.map().await;
        assert_eq!(names(&map["others"]), ["Late payments"]);
        let late = &map["others"][0];
        assert_eq!(
            (&late["health"], &late["line"]),
            (&Value::Null, &json!("Reminds those who pay late"))
        );
    }

    #[tokio::test]
    async fn an_empty_city_is_empty_and_only_for_the_owner() {
        let desk = Desk::new().await;
        assert_eq!(
            desk.map().await,
            json!({
                "agents": 0, "working": 0, "businesses": 0, "production": [], "industries": [], "others": [],
                "headquarters": { "agents": 0, "questions": 0, "chief": null },
                "decisions": [], "now": [],
            })
        );
        let stranger = desk.app.ask("GET", "/api/v1/map", "", "").await;
        assert_eq!(stranger.status, 401);
    }
}
