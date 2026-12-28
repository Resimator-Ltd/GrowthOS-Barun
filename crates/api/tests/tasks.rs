//! One task over HTTP: what the page shows, sending it back, taking that back, and another try.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one task_screen` finds them.
mod task_screen {
    use growthos_domain::gate::Permission;
    use growthos_domain::{AgentId, Currency, Money, TaskId, WorkspaceId};
    use growthos_runtime::records::{
        self, Health, NewAgent, NewBusiness, NewTeam, Running as Runs, Stage,
    };
    use growthos_runtime::run;
    use growthos_runtime::tasks::{self, Change, NewStep, NewTask, Proof, StepState};
    use growthos_store::Work;
    use serde_json::{Value, json};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    use super::common::{Answer, Running, Stream};

    /// The clock of the test stands at 12:15 in Helsinki.
    const NOW: OffsetDateTime = datetime!(2026-12-25 10:15 UTC);
    const STARTED: OffsetDateTime = datetime!(2026-12-25 07:20 UTC);
    const FIRST: i32 = 1;

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    fn number() -> Proof {
        Proof::Number {
            value: "40 of 40".to_owned(),
            label: "scanned invoices now import".to_owned(),
            source: "Test report".to_owned(),
            fetched_at: datetime!(2026-12-25 08:04 UTC),
        }
    }

    /// The api, the owner, and Erik with a task that Maya checks.
    struct Desk {
        app: Running,
        cookie: String,
        maya: AgentId,
        task: TaskId,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            let store = app.database.store();
            let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
            let business = NewBusiness {
                industry: None,
                name: "Invoice check",
                stage: Stage::Selling,
                running: Runs::Fully,
                health: Some(Health::Good),
            };
            let business = records::add_business(&mut work, business).await.unwrap();
            let team = NewTeam {
                business: Some(business),
                name: "Product",
                note: None,
                health: None,
                budget: eur(0),
            };
            let team = records::add_team(&mut work, team).await.unwrap();
            let maya = NewAgent {
                team,
                name: "Maya",
                role: "Manager",
                permission: Permission::Ask,
                reports_to: None,
                checker: None,
                monthly_limit: eur(0),
            };
            let maya = records::add_agent(&mut work, maya, STARTED).await.unwrap();
            let erik = NewAgent {
                team,
                name: "Erik",
                role: "Developer",
                permission: Permission::Ask,
                reports_to: Some(maya),
                checker: Some(maya),
                monthly_limit: eur(0),
            };
            let erik = records::add_agent(&mut work, erik, STARTED).await.unwrap();
            let task = NewTask {
                agent: erik,
                business: Some(business),
                title: "Fix the PDF import for scanned invoices",
                why: "Three customers reported it this week.",
                steps: &[
                    NewStep {
                        text: "Run all 214 tests",
                        who: "Erik",
                    },
                    NewStep {
                        text: "Ship to customers",
                        who: "Erik, after Maya checks",
                    },
                ],
            };
            let task = run::start(&mut work, task, STARTED).await.unwrap();
            work.commit().await.unwrap();
            Self {
                app,
                cookie,
                maya,
                task,
            }
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn change(&self, round: i32, change: Change<'_>, at: OffsetDateTime) {
            let mut work = self.begin().await;
            tasks::change(&mut work, self.task, round, change, at)
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        /// Both steps are done and proven, and Maya said yes, 45 minutes after the start.
        async fn finish(&self) {
            let mut work = self.begin().await;
            for position in [1, 2] {
                tasks::finish_step(&mut work, self.task, FIRST, position, "It works.")
                    .await
                    .unwrap();
            }
            for proof in [
                number(),
                Proof::Link {
                    label: "Test report, 214 of 214 passing".to_owned(),
                    url: "https://github.com/example/runs/1".to_owned(),
                },
                Proof::Picture {
                    alt_text: "Before and after of one scanned invoice".to_owned(),
                    url: "https://files.example/1.png".to_owned(),
                },
            ] {
                tasks::prove(&mut work, self.task, FIRST, &proof)
                    .await
                    .unwrap();
            }
            work.commit().await.unwrap();
            let done = Change::Finish { by: self.maya };
            self.change(FIRST, done, STARTED + Duration::minutes(45))
                .await;
        }

        async fn ask(&self, method: &str, action: &str, body: &str) -> Answer {
            let path = format!("/api/v1/tasks/{}{action}", Uuid::from(self.task));
            self.app.ask(method, &path, &self.cookie, body).await
        }

        async fn read(&self) -> Value {
            let answer = self.ask("GET", "", "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn send_back(&self, text: &str) -> Answer {
            let body = json!({ "text": text, "round": 1 }).to_string();
            self.ask("POST", "/send-back", &body).await
        }

        /// When the task is looked at next.
        async fn next_look(&self) -> Option<OffsetDateTime> {
            let mut work = self.begin().await;
            sqlx::query_scalar(
                "select run_at from app.jobs where subject_id = $1 and done_at is null",
            )
            .bind(Uuid::from(self.task))
            .fetch_optional(work.connection())
            .await
            .unwrap()
        }
    }

    #[tokio::test]
    async fn a_running_task_says_who_does_what_and_what_it_cost() {
        let desk = Desk::new().await;
        let mut work = desk.begin().await;
        tasks::mark_step(&mut work, desk.task, FIRST, 1, StepState::Doing)
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(
            desk.read().await,
            json!({
                "id": Uuid::from(desk.task),
                "title": "Fix the PDF import for scanned invoices",
                "why": "Three customers reported it this week.",
                "state": "running",
                "round": 1,
                "about": "Invoice check",
                "agent": { "name": "Erik", "role": "Developer", "face": null },
                "checker": { "name": "Maya", "role": "Manager", "face": null },
                "startedAt": "2026-12-25T07:20:00Z",
                "finishedAt": null,
                "failed": null,
                "sentBack": null,
                "steps": [
                    { "text": "Run all 214 tests", "who": "Erik", "state": "doing" },
                    { "text": "Ship to customers", "who": "Erik, after Maya checks", "state": "next" },
                ],
                "proof": [],
                // From 09:20 to 12:15 in Helsinki.
                "cost": { "ai": { "cents": 0, "currency": "EUR" }, "minutes": 175 },
            })
        );
    }

    #[tokio::test]
    async fn r15_a_done_task_shows_its_proof() {
        let desk = Desk::new().await;
        desk.finish().await;
        let task = desk.read().await;
        assert_eq!(task["state"], "done");
        assert_eq!(task["finishedAt"], "2026-12-25T08:05:00Z");
        assert_eq!(task["cost"]["minutes"], 45);
        assert_eq!(
            task["proof"],
            json!([
                {
                    "kind": "number",
                    "value": "40 of 40",
                    "label": "scanned invoices now import",
                    "source": "Test report",
                    "updatedAt": "2026-12-25T08:04:00Z",
                },
                {
                    "kind": "link",
                    "label": "Test report, 214 of 214 passing",
                    "url": "https://github.com/example/runs/1",
                },
                {
                    "kind": "picture",
                    "altText": "Before and after of one scanned invoice",
                    "url": "https://files.example/1.png",
                },
            ])
        );
    }

    #[tokio::test]
    async fn the_owner_sends_a_task_back_and_takes_that_back() {
        let desk = Desk::new().await;
        desk.finish().await;
        let sent = desk.send_back("  Test with Swedish invoices too.\n").await;
        assert_eq!(sent.status, 200, "{}", sent.body);
        assert_eq!(sent.body["state"], "sentBack");
        assert_eq!(
            sent.body["sentBack"],
            json!({
                "text": "Test with Swedish invoices too.",
                "at": "2026-12-25T10:15:00Z",
                "byOwner": true,
                "undoUntil": "2026-12-25T10:15:15Z",
            })
        );
        // Erik does not work while it lies there, and begins when the Undo is gone (F48).
        assert_eq!(sent.body["cost"]["minutes"], 45);
        assert_eq!(desk.next_look().await, Some(NOW + Duration::seconds(15)));

        let undone = desk.ask("POST", "/undo-send-back", r#"{"round":1}"#).await;
        assert_eq!(undone.status, 200, "{}", undone.body);
        assert_eq!(undone.body["state"], "done");
        assert_eq!(undone.body["sentBack"], Value::Null);
        assert_eq!(undone.body["finishedAt"], "2026-12-25T08:05:00Z");
        assert_eq!(undone.body, desk.read().await);
    }

    #[tokio::test]
    async fn after_erik_began_again_there_is_no_undo() {
        let desk = Desk::new().await;
        desk.finish().await;
        desk.send_back("Test with Swedish invoices too.").await;
        desk.change(FIRST, Change::GoOn, NOW).await;
        let task = desk.read().await;
        assert_eq!(
            (&task["state"], &task["round"]),
            (&json!("running"), &json!(2))
        );
        // The page still says what the owner wrote, and the proof of the first try proves nothing now.
        assert_eq!(task["sentBack"]["text"], "Test with Swedish invoices too.");
        assert_eq!(task["sentBack"]["undoUntil"], Value::Null);
        assert_eq!(task["proof"], json!([]));
        for round in [1, 2] {
            let body = json!({ "round": round }).to_string();
            let late = desk.ask("POST", "/undo-send-back", &body).await;
            assert_eq!(late.status, 409, "{}", late.body);
            assert_eq!(
                late.body,
                json!({
                    "type": "task-changed",
                    "title": "This task has moved on",
                    "action": "Look at it again, then decide.",
                })
            );
        }
        // Only what is done can be sent back, and only the try that the owner looked at.
        assert_eq!(desk.send_back("Again.").await.status, 409);
        // The minutes of the first try count, and those in between do not.
        desk.app.clock.pass(Duration::minutes(5));
        assert_eq!(desk.read().await["cost"]["minutes"], 50);
    }

    #[tokio::test]
    async fn what_the_checker_sent_back_is_not_the_owners_to_undo() {
        let desk = Desk::new().await;
        let back = Change::Return {
            by: desk.maya,
            text: "The Swedish ones fail.",
        };
        desk.change(FIRST, back, NOW).await;
        let task = desk.read().await;
        assert_eq!(
            task["sentBack"],
            json!({
                "text": "The Swedish ones fail.",
                "at": "2026-12-25T10:15:00Z",
                "byOwner": false,
                "undoUntil": null,
            })
        );
        let undone = desk.ask("POST", "/undo-send-back", r#"{"round":1}"#).await;
        assert_eq!(undone.status, 409);
    }

    #[tokio::test]
    async fn a_failed_task_says_why_and_is_tried_again() {
        let desk = Desk::new().await;
        let why = "3 of 40 scanned invoices still fail.";
        let failed_at = STARTED + Duration::minutes(38);
        desk.change(FIRST, Change::Fail { why }, failed_at).await;
        let task = desk.read().await;
        assert_eq!(task["state"], "failed");
        assert_eq!(task["failed"], why);
        assert_eq!(task["finishedAt"], "2026-12-25T07:58:00Z");
        assert_eq!(task["cost"]["minutes"], 38);

        let again = desk.ask("POST", "/try-again", r#"{"round":1}"#).await;
        assert_eq!(again.status, 200, "{}", again.body);
        assert_eq!(again.body["state"], "running");
        assert_eq!(again.body["round"], 2);
        assert_eq!(again.body["failed"], Value::Null);
        assert_eq!(desk.next_look().await, Some(NOW));
        // Pressed twice, it goes on once.
        let twice = desk.ask("POST", "/try-again", r#"{"round":1}"#).await;
        assert_eq!(twice.status, 409);
        assert_eq!(desk.read().await["round"], 2);
    }

    #[tokio::test]
    async fn the_owner_has_to_say_what_should_change() {
        let desk = Desk::new().await;
        desk.finish().await;
        for text in ["", "  \n ", "\u{200b}", "a\u{0}b"] {
            let refused = desk.send_back(text).await;
            assert_eq!(refused.status, 400, "{text:?} {}", refused.body);
        }
        assert_eq!(desk.read().await["state"], "done");
    }

    #[tokio::test]
    async fn an_open_page_hears_of_a_step_once() {
        let desk = Desk::new().await;
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;
        let told = json!({ "id": Uuid::from(desk.task) });
        let mut work = desk.begin().await;
        tasks::mark_step(&mut work, desk.task, FIRST, 1, StepState::Doing)
            .await
            .unwrap();
        tasks::finish_step(&mut work, desk.task, FIRST, 1, "It works.")
            .await
            .unwrap();
        work.commit().await.unwrap();
        let stop = r#"{"confirm":true}"#;
        let path = "/api/v1/stop-all";
        assert_eq!(
            desk.app.ask("POST", path, &desk.cookie, stop).await.status,
            200
        );
        assert_eq!(stream.event().await, Some(("task.step".to_owned(), told)));
        assert_eq!(stream.event().await.unwrap().0, "stop.changed");
    }

    #[tokio::test]
    async fn a_task_that_is_not_there_is_not_found() {
        let desk = Desk::new().await;
        for (method, path) in [
            ("GET", ""),
            ("POST", "/send-back"),
            ("POST", "/undo-send-back"),
            ("POST", "/try-again"),
        ] {
            let path = format!("/api/v1/tasks/{}{path}", Uuid::nil());
            let body = r#"{"text":"Again.","round":1}"#;
            let answer = desk.app.ask(method, &path, &desk.cookie, body).await;
            assert_eq!(answer.status, 404, "{method} {path}");
            let stranger = desk.app.ask(method, &path, "", body).await;
            assert_eq!(stranger.status, 401, "{method} {path}");
        }
    }
}
