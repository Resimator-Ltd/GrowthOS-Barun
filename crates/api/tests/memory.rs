//! The Memory page and the lessons of a task, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one memory_screen` finds them.
mod memory_screen {
    use growthos_domain::{AgentId, Clock, MemoryId, WorkspaceId};
    use growthos_runtime::memory;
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
            Self { app, cookie }
        }

        async fn with_example() -> Self {
            let desk = Self::new().await;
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

        async fn ask(&self, method: &str, path: &str, body: &str) -> Answer {
            let path = format!("/api/v1{path}");
            self.app.ask(method, &path, &self.cookie, body).await
        }

        async fn page(&self) -> Value {
            let answer = self.ask("GET", "/memory", "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn agent(&self, name: &str) -> AgentId {
            let mut work = self.begin().await;
            let id: Uuid = sqlx::query_scalar("select id from app.agents where name = $1")
                .bind(name)
                .fetch_one(work.connection())
                .await
                .unwrap();
            id.into()
        }

        /// What an agent is given, by its words.
        async fn given(&self, name: &str) -> Vec<String> {
            let agent = self.agent(name).await;
            let mut work = self.begin().await;
            let all = memory::for_agent(&mut work, agent).await.unwrap();
            all.into_iter().map(|one| one.text).collect()
        }

        /// Gives Erik a task of his business and lets him do it.
        async fn done_task(&self) -> Uuid {
            let (erik, maya) = (self.agent("Erik").await, self.agent("Maya").await);
            let now = self.app.clock.now();
            let mut work = self.begin().await;
            sqlx::query("update app.agents set checker_id = $1 where id = $2")
                .bind(Uuid::from(maya))
                .bind(Uuid::from(erik))
                .execute(work.connection())
                .await
                .unwrap();
            let business = memory_business(&mut work).await;
            let new = NewTask {
                agent: erik,
                business: Some(business),
                kind: "fixing",
                title: "Fix the PDF import for scanned invoices",
                why: "Three customers reported it this week.",
                steps: &[NewStep {
                    text: "Run all tests",
                    who: "Erik",
                }],
            };
            let task = run::start(&mut work, new, now).await.unwrap();
            tasks::finish_step(&mut work, task, 1, 1, "It works.")
                .await
                .unwrap();
            let proof = Proof::Link {
                label: "Test report".to_owned(),
                url: "https://example.com/report".to_owned(),
            };
            tasks::prove(&mut work, task, 1, &proof).await.unwrap();
            let done = Change::Finish { by: maya };
            tasks::change(&mut work, task, 1, done, now).await.unwrap();
            work.commit().await.unwrap();
            task.into()
        }
    }

    async fn memory_business(work: &mut Work) -> growthos_domain::BusinessId {
        let id: Uuid =
            sqlx::query_scalar("select id from app.businesses where name = 'Invoice check'")
                .fetch_one(work.connection())
                .await
                .unwrap();
        id.into()
    }

    fn words(all: &Value) -> Vec<&str> {
        let all = all.as_array().unwrap().iter();
        all.map(|one| one["text"].as_str().unwrap()).collect()
    }

    fn find<'a>(page: &'a Value, text: &str) -> &'a Value {
        let all = page["all"].as_array().unwrap();
        let one = all.iter().find(|one| one["text"] == text);
        one.unwrap_or_else(|| panic!("no {text:?} in {page}"))
    }

    fn id(page: &Value, text: &str) -> String {
        find(page, text)["id"].as_str().unwrap().to_owned()
    }

    const WEEKS: &str = "App store review takes three weeks";
    const DAY: &str = "App store review takes about one day";

    #[tokio::test]
    async fn every_line_names_its_source_and_who_uses_it_the_newest_first() {
        let page = Desk::with_example().await.page().await;
        assert_eq!(
            words(&page["all"]),
            [
                "Before any import fix ships, test one invoice from each country",
                "Ask what buyers use today before building",
                DAY,
                WEEKS,
                "Bookkeepers search, they do not scroll",
                "You would rather avoid health and staffing",
            ]
        );
        let lesson = find(&page, "Bookkeepers search, they do not scroll");
        assert!(lesson["id"].as_str().unwrap().parse::<Uuid>().is_ok());
        assert_eq!(
            (&lesson["kind"], &lesson["source"], &lesson["usedBy"]),
            (
                &json!("lesson"),
                &json!({
                    "label": "From 30 days of social ads with no customers",
                    "url": null,
                    // The clock of the test stands two hours after the day of the example.
                    "date": "2026-12-18T12:00:00Z",
                    "by": { "name": "Clara", "role": "Ads manager" },
                }),
                &json!({ "kind": "business", "name": "Invoice check" })
            )
        );
        let yours = find(&page, "You would rather avoid health and staffing");
        assert_eq!(
            (&yours["kind"], &yours["source"]["by"]),
            (&json!("you"), &Value::Null)
        );
        assert_eq!(yours["usedBy"], json!({ "kind": "all", "name": null }));
        let method = find(&page, "Ask what buyers use today before building");
        assert_eq!(
            method["usedBy"],
            json!({ "kind": "role", "name": "Manager" })
        );
        assert_eq!(
            page["conflicts"],
            json!([[id(&page, WEEKS), id(&page, DAY)]])
        );
        assert_eq!(page["deleted"], json!([]));
    }

    #[tokio::test]
    async fn the_one_that_is_right_stays_and_the_other_can_come_back() {
        let desk = Desk::with_example().await;
        assert!(!desk.given("Clara").await.contains(&DAY.to_owned()));
        let page = desk.page().await;
        let (weeks, day) = (id(&page, WEEKS), id(&page, DAY));
        let this = json!({ "other": weeks }).to_string();
        let answer = desk
            .ask("POST", &format!("/memory/{day}/right"), &this)
            .await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["conflicts"], json!([]));
        assert_eq!(words(&answer.body["deleted"]), [WEEKS]);
        assert_eq!(
            answer.body["deleted"][0]["undoUntil"],
            "2027-01-01T10:15:00Z"
        );
        assert!(desk.given("Clara").await.contains(&DAY.to_owned()));

        let back = desk
            .ask("POST", &format!("/memory/{weeks}/restore"), "")
            .await;
        assert_eq!(back.status, 200, "{}", back.body);
        assert_eq!(back.body["conflicts"].as_array().unwrap().len(), 1);
        assert_eq!(back.body["deleted"], json!([]));
    }

    #[tokio::test]
    async fn both_can_be_right() {
        let desk = Desk::with_example().await;
        let page = desk.page().await;
        let (weeks, day) = (id(&page, WEEKS), id(&page, DAY));
        let path = format!("/memory/{weeks}/both-right");
        let answer = desk
            .ask("POST", &path, &json!({ "other": day }).to_string())
            .await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["conflicts"], json!([]));
        assert_eq!(answer.body["all"].as_array().unwrap().len(), 6);
        let given = desk.given("Clara").await;
        assert!(given.contains(&DAY.to_owned()) && given.contains(&WEEKS.to_owned()));
        // Another window still shows the two, and says that one of them is right.
        let this = json!({ "other": day }).to_string();
        for late in ["right", "both-right"] {
            let path = format!("/memory/{weeks}/{late}");
            let again = desk.ask("POST", &path, &this).await;
            assert_eq!(again.status, 409, "{late}");
            assert_eq!(again.body["title"], "This has changed meanwhile");
            assert_eq!(again.body["action"], "Look at it again, then decide.");
        }
        assert_eq!(desk.page().await["all"].as_array().unwrap().len(), 6);
    }

    #[tokio::test]
    async fn a_correction_counts_at_once_and_keeps_the_old_words() {
        let desk = Desk::with_example().await;
        let page = desk.page().await;
        let one = id(&page, "Bookkeepers search, they do not scroll");
        let path = format!("/memory/{one}");
        let words = "Bookkeepers search and ask each other";
        let body = json!({ "text": format!("  {words} ") }).to_string();
        let answer = desk.ask("PATCH", &path, &body).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(find(&answer.body, words)["id"], one);
        assert!(desk.given("Clara").await.contains(&words.to_owned()));
        let mut work = desk.begin().await;
        let one = MemoryId::from(one.parse::<Uuid>().unwrap());
        let before = memory::history(&mut work, one).await.unwrap();
        assert_eq!(before[0].text, "Bookkeepers search, they do not scroll");
        // The owner did it.
        assert_eq!(before[0].changed_by, None);
        for nothing in ["", "  ", "...", "\u{0}"] {
            let body = json!({ "text": nothing }).to_string();
            let answer = desk.ask("PATCH", &path, &body).await;
            assert_eq!(answer.status, 400, "{nothing:?}");
        }
    }

    #[tokio::test]
    async fn r08_deleting_can_be_undone_for_seven_days_and_says_so_after() {
        let desk = Desk::with_example().await;
        let page = desk.page().await;
        let text = "Bookkeepers search, they do not scroll";
        let one = id(&page, text);
        let answer = desk.ask("DELETE", &format!("/memory/{one}"), "").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["all"].as_array().unwrap().len(), 5);
        assert_eq!(words(&answer.body["deleted"]), [text]);
        assert!(!desk.given("Clara").await.contains(&text.to_owned()));
        // Deleted is deleted, also from another window.
        let twice = desk.ask("DELETE", &format!("/memory/{one}"), "").await;
        assert_eq!(twice.status, 200);
        let words = r#"{"text":"Something else"}"#;
        assert_eq!(
            desk.ask("PATCH", &format!("/memory/{one}"), words)
                .await
                .status,
            404
        );

        let mut work = desk.begin().await;
        sqlx::query("update app.memory set deleted_at = deleted_at - interval '7 days', undo_until = undo_until - interval '7 days' where deleted_at is not null")
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        let late = desk
            .ask("POST", &format!("/memory/{one}/restore"), "")
            .await;
        assert_eq!(late.status, 409);
        assert_eq!(late.body["title"], "This can no longer be undone");
        assert_eq!(late.body["action"], "A memory can come back for 7 days.");
        assert_eq!(desk.page().await["deleted"], json!([]));
    }

    #[tokio::test]
    async fn a_lesson_from_a_task_is_for_whom_the_owner_says() {
        for (who, used_by, gets, gets_not) in [
            (
                "agent",
                json!({ "kind": "agent", "name": "Erik" }),
                "Erik",
                "Maya",
            ),
            (
                "business",
                json!({ "kind": "business", "name": "Invoice check" }),
                "Maya",
                "Lena",
            ),
            (
                "role",
                json!({ "kind": "role", "name": "Developer" }),
                "Lena",
                "Maya",
            ),
        ] {
            let desk = Desk::with_example().await;
            let task = desk.done_task().await;
            let text = "Test one invoice from each country we sell in.";
            let body = json!({ "text": format!(" {text} "), "who": who }).to_string();
            let answer = desk
                .ask("POST", &format!("/tasks/{task}/lesson"), &body)
                .await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            assert_eq!(answer.body, json!({ "usedBy": used_by }));
            let page = desk.page().await;
            let lesson = find(&page, text);
            assert_eq!(
                (&lesson["kind"], &lesson["usedBy"]),
                (&json!("lesson"), &used_by)
            );
            assert_eq!(lesson["source"]["label"], "You wrote it on a task");
            assert_eq!(lesson["source"]["date"], "2026-12-25T10:15:00Z");
            assert!(desk.given(gets).await.contains(&text.to_owned()), "{who}");
            assert!(
                !desk.given(gets_not).await.contains(&text.to_owned()),
                "{who}"
            );
        }
    }

    #[tokio::test]
    async fn what_an_agent_learned_stands_on_its_page() {
        let desk = Desk::with_example().await;
        let clara = Uuid::from(desk.agent("Clara").await);
        let page = desk.ask("GET", &format!("/agents/{clara}"), "").await;
        let learned = page.body["learned"].as_array().unwrap();
        // Lessons only, and only those that are for this agent.
        assert_eq!(
            learned.iter().map(|one| &one["text"]).collect::<Vec<_>>(),
            [
                "Before any import fix ships, test one invoice from each country",
                "Bookkeepers search, they do not scroll",
            ]
        );
        assert_eq!(
            learned[1]["source"],
            "From 30 days of social ads with no customers"
        );
        let oliver = Uuid::from(desk.agent("Oliver").await);
        let page = desk.ask("GET", &format!("/agents/{oliver}"), "").await;
        assert_eq!(page.body["learned"], json!([]));
    }

    #[tokio::test]
    async fn what_is_not_there_is_not_found_and_only_the_owner_asks() {
        let desk = Desk::new().await;
        let page = desk.page().await;
        assert_eq!(page, json!({ "all": [], "conflicts": [], "deleted": [] }));
        let nil = Uuid::nil();
        let other = json!({ "other": nil }).to_string();
        for (method, path, body) in [
            ("PATCH", format!("/memory/{nil}"), r#"{"text":"Words"}"#),
            ("DELETE", format!("/memory/{nil}"), ""),
            ("POST", format!("/memory/{nil}/restore"), ""),
            ("POST", format!("/memory/{nil}/right"), other.as_str()),
            ("POST", format!("/memory/{nil}/both-right"), other.as_str()),
            (
                "POST",
                format!("/tasks/{nil}/lesson"),
                r#"{"text":"Words","who":"agent"}"#,
            ),
        ] {
            let answer = desk.ask(method, &path, body).await;
            assert_eq!(answer.status, 404, "{method} {path}");
            let path = format!("/api/v1{path}");
            let stranger = desk.app.ask(method, &path, "", body).await;
            assert_eq!(stranger.status, 401, "{method} {path}");
        }
        let stranger = desk.app.ask("GET", "/api/v1/memory", "", "").await;
        assert_eq!(stranger.status, 401);
    }

    const RULE: &str = "Let Clara move up to €150 a month between ad channels without asking.";

    impl Desk {
        /// Says "Always do this" to the question of Clara, and gives the question and the rule.
        async fn with_rule() -> (Self, Uuid, String) {
            let desk = Self::with_example().await;
            let mut work = desk.begin().await;
            let question: Uuid =
                sqlx::query_scalar("select id from app.questions where always_text is not null")
                    .fetch_one(work.connection())
                    .await
                    .unwrap();
            drop(work);
            let said = json!({ "choice": "yes", "always": true }).to_string();
            let path = format!("/questions/{question}/answer");
            assert_eq!(desk.ask("POST", &path, &said).await.status, 200);
            let page = desk.page().await;
            let rule = page["all"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["isRule"] == true)
                .expect("the rule is in memory");
            let rule = rule["id"].as_str().unwrap().to_owned();
            (desk, question, rule)
        }

        async fn rules(&self) -> Value {
            self.ask("GET", "/questions", "").await.body["rules"].clone()
        }
    }

    #[tokio::test]
    async fn f33_a_rule_stands_in_memory_and_deleting_it_ends_it() {
        let (desk, _, rule) = Desk::with_rule().await;
        let page = desk.page().await;
        assert_eq!(page["all"].as_array().unwrap().len(), 7);
        let now = desk.app.clock.now();
        let now = now
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        assert_eq!(
            page["all"][0],
            json!({
                "id": rule,
                "kind": "you",
                "text": RULE,
                "source": {
                    "label": "Your answer to Clara (Ads manager)",
                    "url": null,
                    "date": now,
                    "by": null,
                },
                "usedBy": { "kind": "agent", "name": "Clara" },
                "isRule": true,
            })
        );
        assert_eq!(desk.rules().await, 1);
        // The gate decides by it. No agent is told that it may.
        assert!(!desk.given("Clara").await.iter().any(|text| text == RULE));

        let answer = desk.ask("DELETE", &format!("/memory/{rule}"), "").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["all"].as_array().unwrap().len(), 6);
        assert_eq!(desk.rules().await, 0);
        // A second window deletes it once more, and nothing stands there twice.
        let again = desk.ask("DELETE", &format!("/memory/{rule}"), "").await;
        assert_eq!(again.status, 200, "{}", again.body);
        let deleted = again.body["deleted"].as_array().unwrap();
        assert_eq!(deleted.len(), 1);
        let note = format!("No longer a rule: {RULE}");
        assert_eq!(deleted[0]["text"], note.as_str());

        // It comes back as a note, and the rule stays off.
        let id = deleted[0]["id"].as_str().unwrap();
        let back = desk.ask("POST", &format!("/memory/{id}/restore"), "").await;
        assert_eq!(back.status, 200, "{}", back.body);
        let one = back.body["all"].as_array().unwrap().iter();
        let one = one.filter(|one| one["text"] == note.as_str());
        let one: Vec<_> = one.collect();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0]["isRule"], false);
        assert_eq!(one[0]["kind"], "you");
        assert_eq!(
            one[0]["source"]["label"],
            "Your answer to Clara (Ads manager)"
        );
        assert_eq!(
            one[0]["usedBy"],
            json!({ "kind": "agent", "name": "Clara" })
        );
        assert_eq!(desk.rules().await, 0);
    }

    #[tokio::test]
    async fn f33_a_rule_cannot_be_corrected_or_brought_back() {
        let (desk, _, rule) = Desk::with_rule().await;
        let words = json!({ "text": "Let Clara move up to €5,000." }).to_string();
        let path = format!("/memory/{rule}");
        assert_eq!(desk.ask("PATCH", &path, &words).await.status, 404);
        assert_eq!(desk.page().await["all"][0]["text"], RULE);
        desk.ask("DELETE", &path, "").await;
        let back = desk.ask("POST", &format!("{path}/restore"), "").await;
        assert_eq!(back.status, 404);
        assert_eq!(desk.rules().await, 0);
    }

    #[tokio::test]
    async fn f33_a_rule_that_ended_with_its_answer_is_not_there() {
        let (desk, question, rule) = Desk::with_rule().await;
        let path = format!("/questions/{question}/undo");
        assert_eq!(desk.ask("POST", &path, "").await.status, 200);
        let page = desk.page().await;
        assert_eq!(page["all"].as_array().unwrap().len(), 6);
        // It was taken back by a slip of a finger, so no note is left of it.
        let answer = desk.ask("DELETE", &format!("/memory/{rule}"), "").await;
        assert_eq!(answer.status, 200);
        assert_eq!(answer.body["deleted"], json!([]));
    }
}
