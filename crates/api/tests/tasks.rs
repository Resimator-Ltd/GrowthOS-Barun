//! One task over HTTP: what the page shows, sending it back, taking that back, and another try.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one task_screen` finds them.
mod task_screen {
    use growthos_domain::gate::{Act, Permission};
    use growthos_domain::{AgentId, BusinessId, Currency, Money, TaskId, WorkspaceId};
    use growthos_gate::{
        self as gate, Action, Deadline, Decided, NewQuestion, NoAnswer, Outcome, Proposer,
    };
    use growthos_runtime::records::{
        self, Health, NewAgent, NewBusiness, NewTeam, Running as Runs, Stage,
    };
    use growthos_runtime::run;
    use growthos_runtime::tasks::{self, Change, NewStep, NewTask, Proof, StepState};
    use growthos_store::Work;
    use serde::{Deserialize, Serialize};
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

    /// Ordinary, so an agent may do it alone.
    #[derive(Serialize, Deserialize)]
    struct Note;

    impl Action for Note {
        const KIND: &'static str = "note";
        const REVERSIBLE: bool = true;
        fn act(&self) -> Act {
            Act::Ordinary("note".to_owned())
        }
        fn cost(&self) -> Money {
            eur(0)
        }
    }

    const fn question(deadline: Deadline) -> NewQuestion<'static> {
        let decided = Decided {
            short: "Noted",
            text: "It is noted.",
        };
        NewQuestion {
            question: "Write it down?",
            recommendation: "Write it down.",
            why: "It is easy to forget.",
            cost: "Nothing.",
            yes: "Write it down",
            no: "Leave it",
            after_yes: decided,
            after_no: decided,
            last_time: None,
            no_answer: NoAnswer {
                text: "nothing is written down.",
                then: None,
            },
            deadline,
            starts_at: None,
            filter: None,
            plan: &[],
            proof: &[],
            always: None,
        }
    }

    /// The api, the owner, and Erik with a task that Maya checks.
    struct Desk {
        app: Running,
        cookie: String,
        business: BusinessId,
        maya: AgentId,
        erik: AgentId,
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
                kind: "fixing",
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
                business,
                maya,
                erik,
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

        /// The checker sends back what is not done yet.
        async fn send_back_open(&self, text: &str) -> Value {
            let back = Change::Return {
                by: self.maya,
                text,
            };
            self.change(FIRST, back, STARTED).await;
            self.read().await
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
                "question": null,
                "round": 1,
                "business": { "id": Uuid::from(desk.business), "name": "Invoice check" },
                "isInBusiness": true,
                "standsStill": false,
                "agent": {
                    "id": Uuid::from(desk.erik), "name": "Erik", "role": "Developer", "face": null,
                },
                "checker": {
                    "id": Uuid::from(desk.maya), "name": "Maya", "role": "Manager", "face": null,
                },
                "startedAt": "2026-12-25T07:20:00Z",
                "finishedAt": null,
                "failed": null,
                "sentBack": null,
                "steps": [
                    { "text": "Run all 214 tests", "who": "Erik", "state": "doing" },
                    { "text": "Ship to customers", "who": "Erik, after Maya checks", "state": "next" },
                ],
                "proof": [],
                // Nobody was at it yet.
                "cost": { "ai": { "cents": 0, "currency": "EUR" }, "minutes": 0 },
            })
        );
    }

    #[tokio::test]
    async fn an_agent_of_a_shared_team_is_not_in_the_business() {
        let desk = Desk::new().await;
        assert_eq!(desk.read().await["isInBusiness"], true);
        let mut work = desk.begin().await;
        sqlx::query("update app.teams set business_id = null")
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        let task = desk.read().await;
        assert_eq!(
            (&task["business"]["name"], &task["isInBusiness"]),
            (&json!("Invoice check"), &json!(false))
        );
    }

    /// R-09: whoever is next at it stands still, so it does too. Whoever is at a step finishes that.
    #[tokio::test]
    async fn r09_a_task_stands_still_with_whoever_is_next() {
        let desk = Desk::new().await;
        let pause = async |who: AgentId, state: &str| {
            let mut work = desk.begin().await;
            sqlx::query(
                "update app.agents set state = $2,
                        paused_at = case when $2 = 'paused' then now() end where id = $1",
            )
            .bind(Uuid::from(who))
            .bind(state)
            .execute(work.connection())
            .await
            .unwrap();
            work.commit().await.unwrap();
        };
        let stands_still = async || desk.read().await["standsStill"].clone();
        // Maya is not next before the steps are done.
        pause(desk.maya, "paused").await;
        assert_eq!(stands_still().await, false);
        pause(desk.maya, "waiting").await;
        let first_step = async || desk.read().await["steps"][0]["state"].clone();
        let mut work = desk.begin().await;
        tasks::mark_step(&mut work, desk.task, FIRST, 1, StepState::Doing)
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(first_step().await, "doing");
        pause(desk.erik, "paused").await;
        assert_eq!(stands_still().await, true);
        assert_eq!(first_step().await, "next");
        let at_work = async |who: Option<AgentId>| {
            let mut work = desk.begin().await;
            tasks::at_work(&mut work, desk.task, 1, who, STARTED)
                .await
                .unwrap();
            work.commit().await.unwrap();
        };
        at_work(Some(desk.erik)).await;
        assert_eq!(stands_still().await, false);
        at_work(None).await;
        let mut work = desk.begin().await;
        for position in [1, 2] {
            tasks::finish_step(&mut work, desk.task, 1, position, "It works.")
                .await
                .unwrap();
        }
        work.commit().await.unwrap();
        // Now Maya is next. She checks nothing while Erik stands still, because he goes on when she sends it back.
        assert_eq!(stands_still().await, true);
        pause(desk.erik, "waiting").await;
        assert_eq!(stands_still().await, false);
        pause(desk.maya, "paused").await;
        assert_eq!(stands_still().await, true);
        // Sent back, it is his turn again, and not hers.
        let sent_back = desk.send_back_open("Test with Swedish invoices too.").await;
        assert_eq!(
            (&sent_back["state"], &sent_back["standsStill"]),
            (&json!("sentBack"), &json!(false))
        );
        pause(desk.erik, "paused").await;
        assert_eq!(stands_still().await, true);
        pause(desk.erik, "waiting").await;
        pause(desk.maya, "waiting").await;
        let stop = r#"{"confirm":true}"#;
        let stopped = desk
            .app
            .ask("POST", "/api/v1/stop-all", &desk.cookie, stop)
            .await;
        assert_eq!(stopped.status, 200, "{}", stopped.body);
        assert_eq!(stands_still().await, true);
    }

    /// What is over does not stand still.
    #[tokio::test]
    async fn a_finished_task_does_not_stand_still() {
        let desk = Desk::new().await;
        desk.finish().await;
        let stop = r#"{"confirm":true}"#;
        desk.app
            .ask("POST", "/api/v1/stop-all", &desk.cookie, stop)
            .await;
        assert_eq!(desk.read().await["standsStill"], false);
    }

    /// A dropped business has no page to go back to.
    #[tokio::test]
    async fn a_dropped_business_is_not_named() {
        let desk = Desk::new().await;
        let mut work = desk.begin().await;
        sqlx::query("update app.businesses set dropped_at = now()")
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        let task = desk.read().await;
        assert_eq!(
            (&task["business"], &task["isInBusiness"]),
            (&Value::Null, &json!(false))
        );
    }

    #[tokio::test]
    async fn r15_a_done_task_shows_its_proof() {
        let desk = Desk::new().await;
        desk.finish().await;
        let task = desk.read().await;
        assert_eq!(task["state"], "done");
        assert_eq!(task["finishedAt"], "2026-12-25T08:05:00Z");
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
    async fn r17_a_figure_says_where_it_comes_from_and_since_when() {
        let desk = Desk::new().await;
        desk.finish().await;
        let task = desk.read().await;
        let proof = task["proof"].as_array().unwrap();
        let figures: Vec<_> = proof.iter().filter(|one| one["kind"] == "number").collect();
        assert!(!figures.is_empty(), "{task}");
        for figure in figures {
            assert_eq!(figure["source"], "Test report");
            assert_eq!(figure["updatedAt"], "2026-12-25T08:04:00Z");
        }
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
                "canUndo": true,
            })
        );
        // Erik begins when the Undo is gone (F48).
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
        assert_eq!(task["sentBack"]["canUndo"], false);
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
                "canUndo": false,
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
        for text in ["", "  \n ", "\u{200b}", "a\u{0}b", "👍", "?", "½"] {
            let refused = desk.send_back(text).await;
            assert_eq!(refused.status, 400, "{text:?} {}", refused.body);
        }
        assert_eq!(desk.read().await["state"], "done");
    }

    /// Only while somebody was at it: not in the queue, not while everything is stopped, and not for
    /// longer than anyone has a job, because then whoever was at it is gone.
    #[tokio::test]
    async fn the_time_is_that_of_the_agents_at_work() {
        let desk = Desk::new().await;
        let at_work = async |who: Option<AgentId>, minute: i64| {
            let mut work = desk.begin().await;
            let at = NOW + Duration::minutes(minute);
            tasks::at_work(&mut work, desk.task, FIRST, who, at)
                .await
                .unwrap();
            work.commit().await.unwrap();
        };
        let minutes = async || desk.read().await["cost"]["minutes"].clone();
        at_work(Some(desk.maya), 0).await;
        desk.app.clock.pass(Duration::minutes(4));
        assert_eq!(minutes().await, 4);
        at_work(None, 5).await;
        assert_eq!(minutes().await, 5);
        // Eight hours in which nobody was at it.
        desk.app.clock.pass(Duration::hours(8));
        assert_eq!(minutes().await, 5);
        // The next turn ends with the task.
        at_work(Some(desk.maya), 500).await;
        let failed_at = NOW + Duration::minutes(503);
        desk.change(FIRST, Change::Fail { why: "No." }, failed_at)
            .await;
        assert_eq!(minutes().await, 8);
        // Another worker takes over from one that is gone.
        desk.ask("POST", "/try-again", r#"{"round":1}"#).await;
        let mut work = desk.begin().await;
        for (who, hour) in [(Some(desk.maya), 10), (None, 20)] {
            let at = NOW + Duration::hours(hour);
            tasks::at_work(&mut work, desk.task, 2, who, at)
                .await
                .unwrap();
        }
        work.commit().await.unwrap();
        assert_eq!(minutes().await, 18);
    }

    /// An agent may do something alone, and still waits until it ran.
    #[tokio::test]
    async fn a_task_waits_for_the_owner_only_when_there_is_a_question() {
        let desk = Desk::new().await;
        let ask = async |permission: Permission, key: &str, deadline: Deadline| {
            let mut work = desk.begin().await;
            let agent = records::agent(&mut work, desk.maya).await.unwrap().unwrap();
            let from = Proposer {
                agent: agent.id,
                team: agent.team,
                role: agent.role,
                business: agent.business,
                permission,
            };
            let asks = question(deadline);
            let outcome = gate::propose(&mut work, &from, &Note, key, Some(&asks), NOW);
            let (action, asked) = match outcome.await.unwrap() {
                Outcome::Asked(action, asked) => (action, Some(asked)),
                Outcome::Approved(action) | Outcome::Refused(action) => (action, None),
            };
            tasks::asked(&mut work, desk.task, FIRST, 1, action, false)
                .await
                .unwrap();
            work.commit().await.unwrap();
            asked.map(Uuid::from)
        };
        let mut work = desk.begin().await;
        tasks::mark_step(&mut work, desk.task, FIRST, 1, StepState::Doing)
            .await
            .unwrap();
        work.commit().await.unwrap();

        assert_eq!(ask(Permission::Act, "alone", Deadline::None).await, None);
        desk.change(FIRST, Change::Wait, NOW).await;
        let task = desk.read().await;
        assert_eq!(
            (&task["state"], &task["question"]),
            (&json!("running"), &Value::Null)
        );

        desk.change(FIRST, Change::GoOn, NOW).await;
        let asked = ask(Permission::Suggest, "asked", Deadline::None)
            .await
            .unwrap();
        desk.change(FIRST, Change::Wait, NOW).await;
        let task = desk.read().await;
        assert_eq!(
            (&task["state"], &task["question"]),
            (&json!("waiting"), &json!(asked))
        );
        // Once it is answered, the owner has nothing more to do.
        let path = format!("/api/v1/questions/{asked}/answer");
        let no = r#"{"choice":"no"}"#;
        assert_eq!(
            desk.app.ask("POST", &path, &desk.cookie, no).await.status,
            200
        );
        assert_eq!(desk.read().await["state"], "running");

        // Nor once its time is over, also before the worker has ended it.
        desk.change(FIRST, Change::GoOn, NOW).await;
        let soon = Deadline::At(NOW + Duration::hours(1));
        ask(Permission::Suggest, "soon", soon).await.unwrap();
        desk.change(FIRST, Change::Wait, NOW).await;
        assert_eq!(desk.read().await["state"], "waiting");
        desk.app.clock.pass(Duration::hours(1));
        assert_eq!(desk.read().await["state"], "running");
        // While everything is stopped no question ends (F15), so a no still counts.
        let stop = r#"{"confirm":true}"#;
        let answer = desk.app.ask("POST", "/api/v1/stop-all", &desk.cookie, stop);
        assert_eq!(answer.await.status, 200);
        assert_eq!(desk.read().await["state"], "waiting");
    }

    /// R-26. The question is about the provider, and the work that waits for it leads there.
    #[tokio::test]
    async fn r26_provider_limit_that_holds_a_task_leads_to_the_question() {
        let desk = Desk::new().await;
        let mut work = desk.begin().await;
        // Somebody else asked first, and one question is enough for all.
        let who = records::agent(&mut work, desk.maya).await.unwrap().unwrap();
        let from = Proposer {
            agent: who.id,
            team: who.team,
            role: who.role,
            business: who.business,
            permission: Permission::Suggest,
        };
        let asks = question(Deadline::None);
        let outcome = gate::propose(&mut work, &from, &Note, "limit", Some(&asks), NOW);
        let Outcome::Asked(action, asked) = outcome.await.unwrap() else {
            panic!("the owner is asked")
        };
        work.commit().await.unwrap();
        desk.change(FIRST, Change::Wait, NOW).await;
        assert_eq!(desk.read().await["question"], Value::Null);
        let mut work = desk.begin().await;
        sqlx::query(
            "update app.tasks set limit_action_id = $2, limit_waits_until = $3 where id = $1",
        )
        .bind(Uuid::from(desk.task))
        .bind(Uuid::from(action))
        .bind(NOW)
        .execute(work.connection())
        .await
        .unwrap();
        work.commit().await.unwrap();
        let task = desk.read().await;
        assert_eq!(
            (&task["state"], &task["question"]),
            (&json!("waiting"), &json!(Uuid::from(asked)))
        );
    }

    /// R-26. The question is about the agent, and the work waits for it all the same.
    #[tokio::test]
    async fn r26_a_task_whose_agent_is_at_its_limit_leads_to_the_question() {
        let desk = Desk::new().await;
        let at_limit = async |agent: AgentId, key: &str| {
            let mut work = desk.begin().await;
            let who = records::agent(&mut work, agent).await.unwrap().unwrap();
            let from = Proposer {
                agent: who.id,
                team: who.team,
                role: who.role,
                business: who.business,
                permission: Permission::Suggest,
            };
            let asks = question(Deadline::None);
            let outcome = gate::propose(&mut work, &from, &Note, key, Some(&asks), NOW);
            let Outcome::Asked(action, asked) = outcome.await.unwrap() else {
                panic!("the owner is asked")
            };
            sqlx::query(
                "update app.agents set limit_action_id = $2, limit_reached_at = $3,
                                       limit_reached_cents = monthly_limit_cents
                  where id = $1",
            )
            .bind(Uuid::from(agent))
            .bind(Uuid::from(action))
            .bind(NOW)
            .execute(work.connection())
            .await
            .unwrap();
            work.commit().await.unwrap();
            json!(Uuid::from(asked))
        };
        let of_maya = at_limit(desk.maya, "maya").await;
        desk.change(FIRST, Change::Wait, NOW).await;
        // Erik is next at it, and he may go on.
        assert_eq!(desk.read().await["state"], "running");
        let of_erik = at_limit(desk.erik, "erik").await;
        let task = desk.read().await;
        assert_eq!(
            (&task["state"], &task["question"]),
            (&json!("waiting"), &of_erik)
        );

        desk.change(FIRST, Change::GoOn, NOW).await;
        assert_eq!(desk.read().await["state"], "running");
        let mut work = desk.begin().await;
        for position in [1, 2] {
            tasks::finish_step(&mut work, desk.task, FIRST, position, "It works.")
                .await
                .unwrap();
        }
        work.commit().await.unwrap();
        desk.change(FIRST, Change::Wait, NOW).await;
        assert_eq!(desk.read().await["question"], of_maya);

        // Work that was sent back waits as well, and it is Erik who does it again.
        desk.change(FIRST, Change::GoOn, NOW).await;
        let back = Change::Return {
            by: desk.maya,
            text: "The headline is missing.",
        };
        desk.change(FIRST, back, NOW).await;
        let task = desk.read().await;
        assert_eq!(
            (&task["state"], &task["question"]),
            (&json!("waiting"), &of_erik)
        );
        assert_eq!(task["sentBack"]["text"], "The headline is missing.");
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
        let mut work = desk.begin().await;
        tasks::mark_step(&mut work, desk.task, FIRST, 1, StepState::Done)
            .await
            .unwrap();
        tasks::at_work(&mut work, desk.task, FIRST, None, NOW)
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
        // A look that changes nothing is not told.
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
