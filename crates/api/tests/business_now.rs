//! One business at this moment, and pausing it, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one business_now` finds them.
mod business_now {
    use growthos_domain::{AgentId, BusinessId, Clock, TaskId, WorkspaceId};
    use growthos_runtime::run;
    use growthos_runtime::tasks::{self, NewStep, NewTask};
    use growthos_runtime::{example, focus, records};
    use growthos_store::Work;
    use serde_json::{Value, json};
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    use super::common::{Answer, Running, Stream};

    /// The example company, and its business "Invoice check".
    struct Desk {
        app: Running,
        cookie: String,
        business: Uuid,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            let mut desk = Self {
                app,
                cookie,
                business: Uuid::nil(),
            };
            let mut work = desk.begin().await;
            let file = include_str!("../../../seed/example.json");
            let now = desk.app.clock.now();
            assert!(example::add(&mut work, file, now).await.unwrap());
            work.commit().await.unwrap();
            desk.business = desk.id("businesses where name = 'Invoice check'").await;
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

        async fn agent(&self, name: &str) -> AgentId {
            let id = self.id(&format!("agents where name = '{name}'")).await;
            AgentId::from(id)
        }

        async fn run(&self, statement: &str) {
            let mut work = self.begin().await;
            sqlx::query(sqlx::AssertSqlSafe(statement.to_owned()))
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn ask(&self, method: &str, path: &str, body: &str) -> Answer {
            let path = format!("/api/v1{path}");
            self.app.ask(method, &path, &self.cookie, body).await
        }

        async fn get(&self, path: &str) -> Value {
            let answer = self.ask("GET", path, "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn page(&self) -> Value {
            self.get(&format!("/businesses/{}/plan", self.business))
                .await
        }

        async fn pause(&self) -> Answer {
            let path = format!("/businesses/{}/pause", self.business);
            self.ask("POST", &path, "").await
        }

        async fn resume(&self, paused_at: &Value) -> Answer {
            let path = format!("/businesses/{}/resume", self.business);
            let body = json!({ "pausedAt": paused_at }).to_string();
            self.ask("POST", &path, &body).await
        }

        async fn focus(&self, text: &str) -> Answer {
            let path = format!("/businesses/{}/focus", self.business);
            let body = json!({ "text": text }).to_string();
            self.ask("PUT", &path, &body).await
        }

        async fn undo_focus(&self, focus: &Value) -> Answer {
            let path = format!("/businesses/{}/focus/undo", self.business);
            let body = json!({ "focus": focus }).to_string();
            self.ask("POST", &path, &body).await
        }

        async fn answers(&self, question: Uuid, choice: &str) {
            let path = format!("/questions/{question}/answer");
            let body = json!({ "choice": choice }).to_string();
            let answer = self.ask("POST", &path, &body).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
        }

        /// The business as the map shows it.
        async fn on_map(&self) -> Value {
            let map = self.get("/map").await;
            let businesses = map["industries"][0]["businesses"].as_array().unwrap();
            let own = |one: &&Value| one["id"] == json!(self.business);
            businesses.iter().find(own).unwrap().clone()
        }

        /// Gives an agent a task of the business, which `checker` checks.
        async fn start(&self, agent: &str, checker: &str, title: &str) {
            let business = Some(self.business.into());
            self.start_for(agent, checker, title, business).await;
        }

        async fn start_for(
            &self,
            agent: &str,
            checker: &str,
            title: &str,
            business: Option<BusinessId>,
        ) -> TaskId {
            let (id, checker) = (self.agent(agent).await, self.agent(checker).await);
            self.run(&format!(
                "update app.agents set checker_id = '{}' where id = '{}'",
                Uuid::from(checker),
                Uuid::from(id)
            ))
            .await;
            let mut work = self.begin().await;
            let new = NewTask {
                agent: id,
                business,
                kind: "ads",
                title,
                why: "It is in the plan.",
                steps: &[NewStep {
                    text: "Do it",
                    who: agent,
                }],
            };
            let task = run::start(&mut work, new, self.app.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
            task
        }

        /// Everybody who may begin no step for the business.
        async fn stands_still(&self, name: &str) -> bool {
            let agent = self.agent(name).await;
            let mut work = self.begin().await;
            records::is_paused(&mut work, agent, Some(self.business.into()))
                .await
                .unwrap()
        }

        async fn log(&self) -> Vec<(String, Value)> {
            let mut work = self.begin().await;
            sqlx::query_as(
                "select event, detail from app.audit_log where event like 'business%' or event like 'focus%' order by id",
            )
            .fetch_all(work.connection())
            .await
            .unwrap()
        }
    }

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    fn member<'a>(page: &'a Value, name: &str) -> &'a Value {
        let team = page["now"]["team"].as_array().unwrap();
        team.iter().find(|one| one["name"] == name).unwrap()
    }

    #[tokio::test]
    async fn it_says_who_does_what_and_whoever_leads_stands_first() {
        let desk = Desk::new().await;
        desk.start("Erik", "Maya", "Fix the PDF import").await;
        let page = desk.page().await;
        let now = &page["now"];
        assert_eq!(
            (&page["paused"], &now["pausedAt"]),
            (&json!(false), &Value::Null)
        );
        let team = now["team"].as_array().unwrap();
        let names: Vec<_> = team
            .iter()
            .map(|one| one["name"].as_str().unwrap())
            .collect();
        assert_eq!(names.first(), Some(&"Maya"));
        assert_eq!(names.len(), 5);
        let erik = member(&page, "Erik");
        assert_eq!(
            (&erik["role"], &erik["state"], &erik["task"]),
            (
                &json!("Developer"),
                &json!("working"),
                &json!("Fix the PDF import")
            )
        );
        // She asked for a bigger budget.
        assert_eq!(member(&page, "Clara")["state"], "waiting");
        let sofia = member(&page, "Sofia");
        assert_eq!(
            (&sofia["state"], &sofia["task"]),
            (&json!("idle"), &Value::Null)
        );
    }

    #[tokio::test]
    async fn whoever_reports_to_nobody_in_the_business_leads_it() {
        let desk = Desk::new().await;
        // Maya, who stood first, reports to Sofia now, and Sofia to the Chief.
        desk.run(
            "update app.agents set reports_to = case name
                    when 'Maya' then (select id from app.agents where name = 'Sofia')
                    else (select id from app.agents where name = 'Victoria') end
              where name in ('Maya', 'Sofia')",
        )
        .await;
        let page = desk.page().await;
        assert_eq!(page["now"]["team"][0]["name"], "Sofia");
    }

    #[tokio::test]
    async fn the_last_decision_is_one_that_still_holds() {
        let desk = Desk::new().await;
        assert_eq!(desk.page().await["now"]["decision"], Value::Null);
        let question = "questions where question like 'Raise the ad budget%'";
        let id = desk.id(question).await;
        // The question says which business it is about, so that its page finds it.
        let inbox = desk.get("/questions").await;
        let open = inbox["open"].as_array().unwrap();
        let asked = open.iter().find(|one| one["id"] == json!(id)).unwrap();
        assert_eq!(asked["about"]["business"], json!(desk.business));
        let path = format!("/questions/{id}/answer");
        let answer = desk.ask("POST", &path, r#"{"choice":"no"}"#).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let decision = desk.page().await["now"]["decision"].clone();
        assert!(!decision["text"].as_str().unwrap().is_empty());
        assert!(decision["decidedAt"].is_string());
        let undone = desk.ask("POST", &format!("/questions/{id}/undo"), "").await;
        assert_eq!(undone.status, 200, "{}", undone.body);
        assert_eq!(desk.page().await["now"]["decision"], Value::Null);
    }

    #[tokio::test]
    async fn a_yes_that_was_not_done_is_no_decision_that_holds() {
        let desk = Desk::new().await;
        let id = desk
            .id("questions where question like 'Raise the ad budget%'")
            .await;
        let path = format!("/questions/{id}/answer");
        let answer = desk.ask("POST", &path, r#"{"choice":"yes"}"#).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert!(desk.page().await["now"]["decision"].is_object());
        desk.run(&format!(
            "update app.actions set state = 'failed', ran_at = now()
              where id = (select action_id from app.questions where id = '{id}')"
        ))
        .await;
        assert_eq!(desk.page().await["now"]["decision"], Value::Null);
    }

    /// R-09: nothing that stands still is called running, on no page.
    #[tokio::test]
    async fn r09_a_paused_business_stands_still_everywhere() {
        let desk = Desk::new().await;
        desk.start("Erik", "Maya", "Fix the PDF import").await;
        let working = desk.get("/overview").await["agentsWorking"]
            .as_i64()
            .unwrap();
        let answer = desk.pause().await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let page = answer.body;
        assert_eq!(
            (&page["paused"], &page["working"]),
            (&json!(true), &json!(0))
        );
        assert!(page["now"]["pausedAt"].is_string());
        for one in page["now"]["team"].as_array().unwrap() {
            assert_eq!(one["state"], "paused", "{one}");
        }
        assert_eq!(member(&page, "Erik")["task"], "Fix the PDF import");
        let on_map = desk.on_map().await;
        assert_eq!(
            (&on_map["paused"], &on_map["working"]),
            (&json!(true), &json!(0))
        );
        let after = desk.get("/overview").await["agentsWorking"].as_i64();
        assert_eq!(after, Some(working - 5));
        let erik = desk
            .get(&format!("/agents/{}", Uuid::from(desk.agent("Erik").await)))
            .await;
        assert_eq!(
            (&erik["state"], &erik["pausedAt"], &erik["businessPaused"]),
            (&json!("paused"), &Value::Null, &json!(true))
        );
        assert_eq!(erik["tasks"][0]["state"], "still");
        // The step that he was at is not done now, and nothing of it is lost.
        let task = desk
            .get(&format!("/tasks/{}", text(&erik["task"]["id"])))
            .await;
        assert_eq!(
            (&task["standsStill"], &task["steps"][0]["state"]),
            (&json!(true), &json!("next"))
        );
        // Neither its own agents nor a shared team begin anything for it.
        assert!(desk.stands_still("Erik").await && desk.stands_still("Amina").await);
        // The others go on.
        let map = desk.get("/map").await;
        let other = &map["industries"][0]["businesses"][1];
        assert_eq!(other["paused"], false);
        assert_ne!(other["working"], 0);
    }

    #[tokio::test]
    async fn it_goes_on_where_it_was_and_starts_nobody_who_was_paused_alone() {
        let desk = Desk::new().await;
        let erik = Uuid::from(desk.agent("Erik").await);
        desk.ask("POST", &format!("/agents/{erik}/pause"), "").await;
        let paused = desk.pause().await.body;
        let since = &paused["now"]["pausedAt"];
        // Pressing twice changes nothing.
        desk.app.clock.pass(Duration::minutes(1));
        assert_eq!(&desk.pause().await.body["now"]["pausedAt"], since);
        let answer = desk.resume(since).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["paused"], false);
        assert_eq!(member(&answer.body, "Erik")["state"], "paused");
        assert_eq!(member(&answer.body, "Sofia")["state"], "idle");
        assert!(desk.stands_still("Erik").await && !desk.stands_still("Sofia").await);
        // A second start finds nothing to do.
        assert_eq!(desk.resume(since).await.status, 200);
        let events: Vec<_> = desk.log().await;
        let expected = json!({ "business": desk.business });
        assert_eq!(
            events,
            [
                ("business_paused".to_owned(), expected.clone()),
                ("business_resumed".to_owned(), expected)
            ]
        );
    }

    #[tokio::test]
    async fn a_start_that_comes_late_ends_no_newer_pause() {
        let desk = Desk::new().await;
        let first = desk.pause().await.body["now"]["pausedAt"].clone();
        assert_eq!(desk.resume(&first).await.status, 200);
        desk.app.clock.pass(Duration::minutes(1));
        let second = desk.pause().await.body["now"]["pausedAt"].clone();
        assert_ne!(first, second);
        let late = desk.resume(&first).await;
        assert_eq!(
            (late.status, &late.body["type"]),
            (409, &json!("paused-again"))
        );
        assert_eq!(desk.page().await["now"]["pausedAt"], second);
    }

    #[tokio::test]
    async fn only_the_owner_pauses_and_only_what_is_there() {
        let desk = Desk::new().await;
        let path = format!("/api/v1/businesses/{}/pause", desk.business);
        assert_eq!(desk.app.ask("POST", &path, "", "").await.status, 401);
        assert_eq!(desk.page().await["paused"], false);
        let nobody = format!("/businesses/{}/pause", Uuid::now_v7());
        assert_eq!(desk.ask("POST", &nobody, "").await.status, 404);
        desk.run("update app.businesses set dropped_at = now()")
            .await;
        assert_eq!(desk.pause().await.status, 404);
        let mut work = desk.begin().await;
        let paused: Vec<Option<OffsetDateTime>> =
            sqlx::query_scalar("select paused_at from app.businesses")
                .fetch_all(work.connection())
                .await
                .unwrap();
        assert!(paused.iter().all(Option::is_none));
    }

    #[tokio::test]
    async fn the_owner_sets_a_focus_and_takes_it_back() {
        let desk = Desk::new().await;
        assert_eq!(desk.page().await["now"]["focus"], Value::Null);
        let first = desk.focus("  Win the café chain.  ").await;
        assert_eq!(first.status, 200, "{}", first.body);
        let first = first.body["now"]["focus"].clone();
        assert_eq!(first["text"], "Win the café chain.");
        assert_eq!(first["undoUntil"], "2026-12-25T10:25:00Z");
        // The same words again are the same focus.
        desk.app.clock.pass(Duration::minutes(1));
        let again = desk.focus("Win the café chain.").await.body;
        assert_eq!(again["now"]["focus"], first);
        let second = desk.focus("Fix the import first.").await.body["now"]["focus"].clone();
        assert_ne!(second["id"], first["id"]);
        // One that does not count any more is not taken back.
        let late = desk.undo_focus(&first["id"]).await;
        assert_eq!(
            (late.status, &late.body["type"]),
            (409, &json!("focus-changed"))
        );
        let back = desk.undo_focus(&second["id"]).await;
        assert_eq!((back.status, &back.body["now"]["focus"]), (200, &first));
        let none = desk.undo_focus(&first["id"]).await;
        assert_eq!(
            (none.status, &none.body["now"]["focus"]),
            (200, &Value::Null)
        );
        // Twice is once.
        assert_eq!(desk.undo_focus(&first["id"]).await.status, 409);
        let events: Vec<_> = desk
            .log()
            .await
            .into_iter()
            .map(|(event, detail)| {
                assert_eq!(detail["business"], json!(desk.business));
                (event, detail["focus"].clone())
            })
            .collect();
        let of = |event: &str, focus: &Value| (event.to_owned(), focus["id"].clone());
        assert_eq!(
            events,
            [
                of("focus_set", &first),
                of("focus_set", &second),
                of("focus_undone", &second),
                of("focus_undone", &first),
            ]
        );
    }

    /// R-08: ten minutes, and not a second more.
    #[tokio::test]
    async fn r08_a_focus_is_taken_back_for_ten_minutes() {
        let desk = Desk::new().await;
        let focus = desk.focus("Win the café chain.").await.body["now"]["focus"].clone();
        desk.app.clock.pass(Duration::minutes(10));
        let late = desk.undo_focus(&focus["id"]).await;
        assert_eq!(
            (late.status, &late.body["type"]),
            (409, &json!("undo-over"))
        );
        assert_eq!(desk.page().await["now"]["focus"], focus);
        desk.app.clock.pass(-Duration::seconds(1));
        assert_eq!(desk.undo_focus(&focus["id"]).await.status, 200);
    }

    #[tokio::test]
    async fn a_focus_says_something_short_about_a_business_that_is_there() {
        let desk = Desk::new().await;
        for text in ["", "  \n ", &"a".repeat(501)] {
            assert_eq!(desk.focus(text).await.status, 400, "{text}");
        }
        assert_eq!(desk.focus(&"é".repeat(500)).await.status, 200);
        let other = desk.id("businesses where name = 'Late payments'").await;
        let focus = desk.page().await["now"]["focus"]["id"].clone();
        let path = format!("/businesses/{other}/focus/undo");
        let body = json!({ "focus": focus }).to_string();
        assert_eq!(desk.ask("POST", &path, &body).await.status, 409);
        let path = format!("/api/v1/businesses/{}/focus", desk.business);
        let answer = desk.app.ask("PUT", &path, "", r#"{"text":"Mine."}"#).await;
        assert_eq!(answer.status, 401);
        desk.run("update app.businesses set dropped_at = now()")
            .await;
        assert_eq!(desk.focus("Too late.").await.status, 404);
        assert_eq!(desk.undo_focus(&focus).await.status, 404);
    }

    #[tokio::test]
    async fn two_windows_that_set_a_focus_at_once_leave_the_last_one() {
        let desk = Desk::new().await;
        let (one, two) = tokio::join!(desk.focus("One."), desk.focus("Two."));
        assert_eq!((one.status, two.status), (200, 200));
        let counts = desk.page().await["now"]["focus"].clone();
        let (one, two) = (&one.body["now"]["focus"], &two.body["now"]["focus"]);
        let before = if &counts == one { two } else { one };
        let back = desk.undo_focus(&counts["id"]).await.body;
        assert_eq!(&back["now"]["focus"], before);
    }

    /// R-09: a shared team goes on, but not with the work for a business that is paused.
    #[tokio::test]
    async fn r09_what_a_shared_team_does_for_a_paused_business_stands_still_too() {
        let desk = Desk::new().await;
        desk.start("Amina", "Peter", "Find buyers for it").await;
        let amina = format!("/agents/{}", Uuid::from(desk.agent("Amina").await));
        assert_eq!(desk.get(&amina).await["state"], "working");
        let state = |page: &Value| {
            let teams = page["teams"].as_array().unwrap();
            let ideas = teams.iter().find(|one| one["name"] == "Idea factory");
            ideas.unwrap()["plan"][0]["state"].clone()
        };
        assert_eq!(state(&desk.page().await), "next");
        let paused = desk.pause().await.body;
        assert_eq!(state(&paused), "still");
        // She is not paused and can do something else.
        let page = desk.get(&amina).await;
        assert_eq!(page["tasks"][0]["state"], "still");
        let task = desk
            .get(&format!("/tasks/{}", text(&page["tasks"][0]["id"])))
            .await;
        assert_eq!(
            (&task["state"], &task["standsStill"]),
            (&json!("running"), &json!(true))
        );
        assert_eq!(
            (&page["state"], &page["task"]),
            (&json!("idle"), &Value::Null)
        );
        desk.resume(&paused["now"]["pausedAt"]).await;
        assert_eq!(desk.get(&amina).await["state"], "working");
        assert_eq!(state(&desk.page().await), "next");
    }

    #[tokio::test]
    async fn a_yes_that_the_emergency_stop_ended_is_no_decision_that_holds() {
        let desk = Desk::new().await;
        let id = desk
            .id("questions where question like 'Raise the ad budget%'")
            .await;
        desk.answers(id, "yes").await;
        assert!(desk.page().await["now"]["decision"].is_object());
        let stop = desk.ask("POST", "/stop-all", r#"{"confirm":true}"#).await;
        assert_eq!(stop.status, 200, "{}", stop.body);
        assert_eq!(desk.page().await["now"]["decision"], Value::Null);
    }

    /// Every page hears of it at once: the event of each agent.
    #[tokio::test]
    async fn a_pause_and_a_start_are_told_to_every_page() {
        let desk = Desk::new().await;
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;
        let paused = desk.pause().await.body;
        let team = paused["now"]["team"].as_array().unwrap();
        for _ in team {
            let (name, about) = stream.event().await.unwrap();
            assert_eq!(name, "agent.state");
            assert!(team.iter().any(|one| one["id"] == about["id"]), "{about}");
        }
        desk.resume(&paused["now"]["pausedAt"]).await;
        assert_eq!(stream.event().await.unwrap().0, "agent.state");
    }

    /// R-09: the work of Amina is done, and nobody checks it while Erik stands still with his business. An older
    /// task of hers goes on.
    #[tokio::test]
    async fn r09_work_that_waits_for_a_checker_who_stands_still_does_too() {
        let desk = Desk::new().await;
        let amina = format!("/agents/{}", Uuid::from(desk.agent("Amina").await));
        let task = desk.start_for("Amina", "Erik", "Find buyers", None).await;
        let mut work = desk.begin().await;
        tasks::finish_step(&mut work, task, 1, 1, "Ten of them.")
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.get(&amina).await["state"], "working");
        let paused = desk.pause().await.body;
        let page = desk.get(&amina).await;
        assert_eq!(
            (&page["state"], &page["task"], &page["tasks"][0]["state"]),
            (&json!("idle"), &Value::Null, &json!("still"))
        );
        desk.resume(&paused["now"]["pausedAt"]).await;
        desk.app.clock.pass(-Duration::minutes(1));
        desk.start_for("Amina", "Peter", "Read the forums", None)
            .await;
        desk.pause().await;
        let page = desk.get(&amina).await;
        assert_eq!(
            (&page["state"], &page["task"]["title"]),
            (&json!("working"), &json!("Read the forums"))
        );
    }

    /// The second window waits for the first, and then finds the same words there.
    #[tokio::test]
    async fn the_same_focus_from_two_windows_stands_there_once() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        let set = async || {
            let mut work = desk.begin().await;
            let set = focus::set(&mut work, desk.business.into(), "Win the café chain.", now).await;
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            work.commit().await.unwrap();
            set.unwrap()
        };
        let (one, two) = tokio::join!(set(), set());
        assert!(one.is_some() != two.is_some(), "{one:?} {two:?}");
    }

    /// The words stay as the owner wrote them, whatever the program does.
    #[tokio::test]
    async fn a_focus_is_neither_changed_nor_deleted() {
        let desk = Desk::new().await;
        assert_eq!(desk.focus("Win the café chain.").await.status, 200);
        for statement in [
            "update app.focuses set text = 'Something else'",
            "delete from app.focuses",
        ] {
            let mut work = desk.begin().await;
            let refused = sqlx::query(statement).execute(work.connection()).await;
            let refused = refused.unwrap_err();
            let code = refused.as_database_error().unwrap().code();
            assert_eq!(code.as_deref(), Some("42501"), "{statement}");
        }
    }
}
