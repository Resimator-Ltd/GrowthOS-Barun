//! The plan and the results of one business, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one business_plan` finds them.
mod business_plan {
    use growthos_domain::{AgentId, BusinessId, Clock, TaskId, TeamId, WorkspaceId};
    use growthos_runtime::plan::{self, Miss, NewGoal, Reached};
    use growthos_runtime::tasks::{self, Change, NewStep, NewTask, Proof};
    use growthos_runtime::{example, run};
    use growthos_store::Work;
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::common::{Answer, Running};

    struct Desk {
        app: Running,
        cookie: String,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            let desk = Self { app, cookie };
            let mut work = desk.begin().await;
            let file = include_str!("../../../seed/example.json");
            let now = desk.app.clock.now();
            assert!(example::add(&mut work, file, now).await.unwrap());
            work.commit().await.unwrap();
            desk
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn id(&self, what: &str) -> Uuid {
            let mut work = self.begin().await;
            // The statements are those of this file.
            sqlx::query_scalar(sqlx::AssertSqlSafe(format!("select id from app.{what}")))
                .fetch_one(work.connection())
                .await
                .unwrap()
        }

        async fn run(&self, statement: &str) {
            let mut work = self.begin().await;
            sqlx::query(sqlx::AssertSqlSafe(statement.to_owned()))
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn business(&self, name: &str) -> Uuid {
            self.id(&format!("businesses where name = '{name}'")).await
        }

        async fn read(&self, business: Uuid) -> Answer {
            let path = format!("/api/v1/businesses/{business}/plan");
            self.app.ask("GET", &path, &self.cookie, "").await
        }

        async fn plan(&self, business: Uuid) -> Value {
            let answer = self.read(business).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn set(&self, business: Uuid, body: &Value) -> Answer {
            let path = format!("/api/v1/businesses/{business}/goal");
            let body = body.to_string();
            self.app.ask("PUT", &path, &self.cookie, &body).await
        }

        /// Gives Clara a task of the business, which Maya checks.
        async fn start(&self, title: &str) -> TaskId {
            let clara = AgentId::from(self.id("agents where name = 'Clara'").await);
            self.run(
                "update app.agents set checker_id = (select id from app.agents where name = 'Maya')
                  where name = 'Clara'",
            )
            .await;
            let business = self.business("Invoice check").await;
            let mut work = self.begin().await;
            let new = NewTask {
                agent: clara,
                business: Some(business.into()),
                kind: "ads",
                title,
                why: "It is in the plan.",
                steps: &[NewStep {
                    text: "Do it",
                    who: "Clara",
                }],
            };
            let task = run::start(&mut work, new, self.app.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
            task
        }

        async fn finish(&self, task: TaskId) {
            let maya = AgentId::from(self.id("agents where name = 'Maya'").await);
            let mut work = self.begin().await;
            tasks::finish_step(&mut work, task, 1, 1, "It works.")
                .await
                .unwrap();
            let proof = Proof::Link {
                label: "Report".to_owned(),
                url: "https://example.com/report".to_owned(),
            };
            tasks::prove(&mut work, task, 1, &proof).await.unwrap();
            let done = Change::Finish { by: maya };
            let now = self.app.clock.now();
            tasks::change(&mut work, task, 1, done, now).await.unwrap();
            work.commit().await.unwrap();
        }
    }

    /// The team in which Clara works.
    fn team(plan: &Value) -> &Value {
        let teams = plan["teams"].as_array().unwrap();
        teams
            .iter()
            .find(|one| one["name"] == "Invoice check")
            .unwrap()
    }

    #[tokio::test]
    async fn a_business_without_a_plan_says_only_what_is_known() {
        let desk = Desk::new().await;
        let id = desk.business("Route day").await;
        let mut plan = desk.plan(id).await;
        let teams = plan["teams"].take();
        // Who does what now has its own tests.
        assert!(plan["now"].take().is_object());
        assert_eq!(
            plan,
            json!({
                "id": id,
                "name": "Route day",
                "industry": null,
                "launched": false,
                "health": "Act",
                "stage": "Validating",
                "running": "none",
                "paused": false,
                "now": null,
                "agents": 2,
                "working": 2,
                "goal": null,
                "teams": null,
                "week": { "doneWithProof": 0, "sentBack": 0 },
            })
        );
        let teams = teams.as_array().unwrap();
        assert_eq!(teams.len(), 1);
        assert_eq!(teams[0]["name"], "Route day");
        for nothing in ["plan", "wins", "misses"] {
            assert_eq!(teams[0][nothing], json!([]), "{nothing}");
        }
        assert_eq!(teams[0]["goal"], Value::Null);
    }

    #[tokio::test]
    async fn the_work_the_results_and_the_goals_stand_with_their_team() {
        let desk = Desk::new().await;
        let business = desk.business("Late payments").await;
        let at = desk.app.clock.now();
        let before = desk.plan(business).await;
        assert_eq!(before["goal"], Value::Null);
        let team = TeamId::from(desk.id("teams where name = 'Late payments'").await);
        let business = BusinessId::from(business);
        let mut work = desk.begin().await;
        for of in [None, Some(team)] {
            let new = NewGoal {
                business,
                team: of,
                text: "Talks with buyers this week",
                target: 8,
                by: None,
            };
            plan::set_goal(&mut work, new, at).await.unwrap();
        }
        let goal = plan::goals(&mut work, business).await.unwrap().remove(0);
        let reached = Reached {
            amount: 5,
            source: "Growth OS.".to_owned(),
            at,
        };
        assert!(plan::measure(&mut work, goal.id, &reached).await.unwrap());
        let miss = Miss {
            business,
            team,
            text: "The first letter was too long.",
            learned: Some("Say it in three lines."),
            task: None,
        };
        plan::went_wrong(&mut work, miss, at).await.unwrap();
        work.commit().await.unwrap();

        let plan = desk.plan(business.into()).await;
        let when = at
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        assert_eq!(
            plan["goal"],
            json!({
                "text": "Talks with buyers this week",
                "target": 8,
                "reached": { "amount": 5, "source": "Growth OS", "updatedAt": when },
            })
        );
        let shown = &plan["teams"][0];
        assert_eq!(
            shown["goal"],
            json!({ "text": "Talks with buyers this week", "target": 8, "reached": null })
        );
        assert_eq!(
            shown["misses"],
            json!([{ "text": "The first letter was too long.", "learned": "Say it in three lines." }])
        );
    }

    #[tokio::test]
    async fn the_example_has_goals_with_their_sources_and_what_went_wrong() {
        let desk = Desk::new().await;
        let plan = desk.plan(desk.business("Invoice check").await).await;
        assert_eq!(plan["goal"]["target"], 20);
        assert_eq!(plan["goal"]["reached"]["amount"], 14);
        assert_eq!(plan["goal"]["reached"]["source"], "Stripe");
        let team = team(&plan);
        assert_eq!(team["goal"]["text"], "Customers from ads this month");
        assert_eq!(team["wins"], json!([]));
        let misses = team["misses"].as_array().unwrap();
        assert_eq!(misses.len(), 2);
        // The newest first.
        assert_eq!(misses[0]["text"], "The first fix broke Swedish invoices.");
    }

    #[tokio::test]
    async fn work_goes_from_next_to_done_and_a_win_leads_to_it() {
        let desk = Desk::new().await;
        let business = desk.business("Invoice check").await;
        let task = desk.start("Test a new headline").await;
        let id = Uuid::from(task);
        let state = async || {
            let plan = desk.plan(business).await;
            let tasks = team(&plan)["plan"].as_array().unwrap().clone();
            assert_eq!(tasks.len(), 1);
            assert_eq!(tasks[0]["id"], json!(id));
            assert_eq!(tasks[0]["text"], "Test a new headline");
            assert_eq!(tasks[0]["who"], "Clara");
            tasks[0]["state"].clone()
        };
        assert_eq!(state().await, "next");
        // R-09: what stands still is not called next.
        desk.run("update app.agents set state = 'paused', paused_at = now() where name = 'Clara'")
            .await;
        assert_eq!(state().await, "still");
        desk.run("update app.tasks set at_work = agent_id, at_work_since = now()")
            .await;
        assert_eq!(state().await, "doing");
        desk.run("update app.tasks set at_work = null, at_work_since = null")
            .await;
        desk.run("update app.agents set state = 'working', paused_at = null where name = 'Clara'")
            .await;
        desk.finish(task).await;
        assert_eq!(state().await, "done");

        let mut work = desk.begin().await;
        let now = desk.app.clock.now();
        let text = "Search ads brought four customers.";
        assert!(plan::went_well(&mut work, task, text, now).await.unwrap());
        work.commit().await.unwrap();
        let plan = desk.plan(business).await;
        assert_eq!(team(&plan)["wins"], json!([{ "text": text, "task": id }]));
        assert_eq!(plan["week"], json!({ "doneWithProof": 1, "sentBack": 0 }));

        // Sent back by the owner it is no win any more.
        let path = format!("/api/v1/tasks/{id}/send-back");
        let body = json!({ "text": "The wrong headline.", "round": 1 }).to_string();
        let sent = desk.app.ask("POST", &path, &desk.cookie, &body).await;
        assert_eq!(sent.status, 200, "{}", sent.body);
        let plan = desk.plan(business).await;
        assert_eq!(team(&plan)["wins"], json!([]));
        assert_eq!(plan["week"], json!({ "doneWithProof": 0, "sentBack": 1 }));
        assert_eq!(state().await, "sent-back");
    }

    #[tokio::test]
    async fn a_shared_team_stands_there_only_with_its_work_for_the_business() {
        let desk = Desk::new().await;
        let business = desk.business("Invoice check").await;
        let names = async || {
            let plan = desk.plan(business).await;
            let teams = plan["teams"].as_array().unwrap().iter();
            teams
                .map(|one| one["name"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names().await, ["Invoice check"]);
        desk.start("Test a new headline").await;
        desk.run(
            "update app.agents set team_id = (select id from app.teams where name = 'Memory')
              where name = 'Clara'",
        )
        .await;
        let mut both = names().await;
        both.sort();
        assert_eq!(both, ["Invoice check", "Memory"]);
    }

    #[tokio::test]
    async fn the_owner_changes_the_goal_of_the_business() {
        let desk = Desk::new().await;
        let business = desk.business("Late payments").await;
        let goal = json!({ "text": "  Paying customers by 31 January ", "target": 20 });
        let answer = desk.set(business, &goal).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let expected = json!({
            "text": "Paying customers by 31 January", "target": 20, "reached": null,
        });
        assert_eq!(answer.body["goal"], expected);
        assert_eq!(desk.plan(business).await["goal"], expected);
        for wrong in [
            json!({ "text": " ", "target": 20 }),
            json!({ "text": "Customers", "target": 0 }),
            json!({ "text": "Customers", "target": -1 }),
            json!({ "text": "Customers", "target": 1_000_000_001 }),
            json!({ "text": "Customers", "target": 99_999_999_999_i64 }),
            json!({ "text": "Customers" }),
        ] {
            assert_eq!(desk.set(business, &wrong).await.status, 400, "{wrong}");
        }
        assert_eq!(desk.plan(business).await["goal"], expected);
    }

    #[tokio::test]
    async fn one_that_is_not_there_is_not_found() {
        let desk = Desk::new().await;
        let goal = json!({ "text": "Customers", "target": 20 });
        let dropped = desk.business("Quote maker").await;
        desk.run("update app.businesses set dropped_at = now() where name = 'Quote maker'")
            .await;
        for id in [Uuid::now_v7(), dropped] {
            assert_eq!(desk.read(id).await.status, 404);
            assert_eq!(desk.set(id, &goal).await.status, 404);
        }
        let none: i64 = {
            let mut work = desk.begin().await;
            sqlx::query_scalar("select count(*) from app.goals where business_id = $1")
                .bind(dropped)
                .fetch_one(work.connection())
                .await
                .unwrap()
        };
        assert_eq!(none, 0);
        let path = format!("/api/v1/businesses/{dropped}/plan");
        let stranger = desk.app.ask("GET", &path, "", "").await;
        assert_eq!(stranger.status, 401);
    }

    #[tokio::test]
    async fn a_business_knows_the_page_of_its_industry() {
        let desk = Desk::new().await;
        let invoices = desk.business("Invoice check").await;
        let finance = desk.id("industries where name = 'Finance tech'").await;
        assert_eq!(
            desk.plan(invoices).await["industry"],
            json!({ "id": finance, "name": "Finance tech" })
        );
    }
}
