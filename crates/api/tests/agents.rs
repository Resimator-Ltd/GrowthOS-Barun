//! One agent over HTTP: what it does, what it may do, and pausing it.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one agent_screen` finds them.
mod agent_screen {
    use growthos_domain::gate::{Act, Permission};
    use growthos_domain::{AgentId, BusinessId, Currency, Money, TaskId, TeamId, WorkspaceId};
    use growthos_gate::{
        self as gate, Action, Deadline, Decided, NewQuestion, NoAnswer, Outcome, Proposer,
    };
    use growthos_runtime::records::{
        self, Health, NewAgent, NewBusiness, NewTeam, Running as Runs, Stage,
    };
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
    const HIRED: OffsetDateTime = datetime!(2026-10-02 06:00 UTC);

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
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

    const fn question() -> NewQuestion<'static> {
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
            deadline: Deadline::None,
            starts_at: None,
            filter: None,
            plan: &[],
            proof: &[],
            always: None,
        }
    }

    /// The api, the owner, and Clara, whose work Maya checks.
    struct Desk {
        app: Running,
        cookie: String,
        business: BusinessId,
        team: TeamId,
        maya: AgentId,
        clara: AgentId,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            let mut work = app
                .database
                .store()
                .begin(WorkspaceId::FIRST)
                .await
                .unwrap();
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
                name: "Marketing",
                note: None,
                health: None,
                budget: eur(0),
            };
            let team = records::add_team(&mut work, team).await.unwrap();
            let maya = agent(&mut work, team, "Maya", "Manager", None, None).await;
            let clara = agent(
                &mut work,
                team,
                "Clara",
                "Ads manager",
                Some(maya),
                Some(maya),
            )
            .await;
            work.commit().await.unwrap();
            Self {
                app,
                cookie,
                business,
                team,
                maya,
                clara,
            }
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn task(&self, title: &str, at: OffsetDateTime) -> TaskId {
            let mut work = self.begin().await;
            let new = NewTask {
                agent: self.clara,
                business: None,
                kind: "fixing",
                title,
                why: "It is part of the plan.",
                steps: &[NewStep {
                    text: "Do it",
                    who: "Clara",
                }],
            };
            let task = tasks::start(&mut work, new, at).await.unwrap();
            work.commit().await.unwrap();
            task
        }

        async fn finish(&self, task: TaskId, at: OffsetDateTime) {
            let mut work = self.begin().await;
            tasks::finish_step(&mut work, task, 1, 1, "Done.")
                .await
                .unwrap();
            let proof = Proof::Link {
                label: "ad account report".to_owned(),
                url: "https://ads.example/1".to_owned(),
            };
            tasks::prove(&mut work, task, 1, &proof).await.unwrap();
            let done = Change::Finish { by: self.maya };
            tasks::change(&mut work, task, 1, done, at).await.unwrap();
            work.commit().await.unwrap();
        }

        async fn ask(&self, method: &str, action: &str, body: &str) -> Answer {
            let path = format!("/api/v1/agents/{}{action}", Uuid::from(self.clara));
            self.app.ask(method, &path, &self.cookie, body).await
        }

        async fn read(&self) -> Value {
            let answer = self.ask("GET", "", "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        /// What the log says that the owner did.
        async fn log(&self) -> Vec<(String, Value)> {
            let mut work = self.begin().await;
            let rows: Vec<(String, String)> = sqlx::query_as(
                "select event, detail::text from app.audit_log where actor = 'owner' order by id",
            )
            .fetch_all(work.connection())
            .await
            .unwrap();
            rows.into_iter()
                .map(|(event, detail)| (event, serde_json::from_str(&detail).unwrap()))
                .collect()
        }
    }

    async fn agent(
        work: &mut Work,
        team: TeamId,
        name: &str,
        role: &str,
        reports_to: Option<AgentId>,
        checker: Option<AgentId>,
    ) -> AgentId {
        let new = NewAgent {
            team,
            name,
            role,
            permission: Permission::Ask,
            reports_to,
            checker,
            monthly_limit: eur(0),
        };
        records::add_agent(work, new, HIRED).await.unwrap()
    }

    #[tokio::test]
    async fn an_agent_with_nothing_to_do() {
        let desk = Desk::new().await;
        assert_eq!(
            desk.read().await,
            json!({
                "id": Uuid::from(desk.clara),
                "name": "Clara",
                "role": "Ads manager",
                "face": null,
                "business": { "id": Uuid::from(desk.business), "name": "Invoice check" },
                "team": "Marketing",
                "since": "2026-10-02T06:00:00Z",
                "state": "idle",
                "pausedAt": null,
                "businessPaused": false,
                "question": null,
                "task": null,
                "stuck": null,
                "permission": "ask",
                "tasksWithProof": 0,
                "tasks": [],
                "learned": [],
                "checker": {
                    "id": Uuid::from(desk.maya), "name": "Maya", "role": "Manager", "face": null,
                },
            })
        );
    }

    /// It has no page to go back to.
    #[tokio::test]
    async fn a_dropped_business_is_not_named() {
        let desk = Desk::new().await;
        let mut work = desk.begin().await;
        sqlx::query("update app.businesses set dropped_at = now()")
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.read().await["business"], Value::Null);
    }

    #[tokio::test]
    async fn an_agent_at_work_shows_its_task_and_the_latest_ones() {
        let desk = Desk::new().await;
        let old = desk.task("Weekly ad report", HIRED).await;
        desk.finish(old, datetime!(2026-11-30 21:59 UTC)).await;
        let done = desk.task("Move €60", NOW - Duration::days(2)).await;
        // The first minute of December in Helsinki counts for this month, the one before does not.
        desk.finish(done, datetime!(2026-11-30 22:00 UTC)).await;
        let now = desk.task("Test a headline", NOW - Duration::hours(2)).await;
        let page = desk.read().await;
        assert_eq!(page["state"], "working");
        assert_eq!(
            page["task"],
            json!({
                "id": Uuid::from(now),
                "title": "Test a headline",
                "startedAt": "2026-12-25T08:15:00Z",
            })
        );
        assert_eq!(page["tasksWithProof"], 1);
        assert_eq!(
            page["tasks"],
            json!([
                {
                    "id": Uuid::from(now), "title": "Test a headline", "state": "running",
                    "startedAt": "2026-12-25T08:15:00Z", "finishedAt": null, "proof": null,
                },
                {
                    "id": Uuid::from(done), "title": "Move €60", "state": "done",
                    "startedAt": "2026-12-23T10:15:00Z", "finishedAt": "2026-11-30T22:00:00Z",
                    "proof": "ad account report",
                },
                {
                    "id": Uuid::from(old), "title": "Weekly ad report", "state": "done",
                    "startedAt": "2026-10-02T06:00:00Z", "finishedAt": "2026-11-30T21:59:00Z",
                    "proof": "ad account report",
                },
            ])
        );
    }

    #[tokio::test]
    async fn whoever_checks_is_at_work_too() {
        let desk = Desk::new().await;
        let task = desk.task("Test a headline", NOW).await;
        let mut work = desk.begin().await;
        tasks::at_work(&mut work, task, 1, Some(desk.maya), NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        let path = format!("/api/v1/agents/{}", Uuid::from(desk.maya));
        let maya = desk.app.ask("GET", &path, &desk.cookie, "").await.body;
        assert_eq!(maya["state"], "working");
        assert_eq!(maya["task"]["title"], "Test a headline");
        assert_eq!(maya["tasks"], json!([]));
        assert_eq!(maya["checker"], Value::Null);
    }

    #[tokio::test]
    async fn an_agent_whose_last_task_failed_is_stuck() {
        let desk = Desk::new().await;
        let task = desk.task("Test a headline", HIRED).await;
        let mut work = desk.begin().await;
        let fail = Change::Fail {
            why: "Google Ads asks for a new sign-in.",
        };
        tasks::change(&mut work, task, 1, fail, NOW).await.unwrap();
        work.commit().await.unwrap();
        let page = desk.read().await;
        assert_eq!(page["state"], "stuck");
        assert_eq!(
            page["stuck"],
            json!({ "task": Uuid::from(task), "why": "Google Ads asks for a new sign-in." })
        );
        // It is not stuck while it does something else.
        desk.task("Weekly ad report", NOW).await;
        let page = desk.read().await;
        assert_eq!(
            (&page["state"], &page["stuck"]),
            (&json!("working"), &Value::Null)
        );
    }

    #[tokio::test]
    async fn an_agent_that_asked_waits_for_the_owner() {
        let desk = Desk::new().await;
        desk.task("Test a headline", NOW).await;
        let mut work = desk.begin().await;
        let clara = Proposer {
            agent: desk.clara,
            team: desk.team,
            role: "Ads manager".to_owned(),
            business: None,
            permission: Permission::Suggest,
        };
        let asks = question();
        let asked = gate::propose(&mut work, &clara, &Note, "one", Some(&asks), NOW).await;
        work.commit().await.unwrap();
        let Ok(Outcome::Asked(_, id)) = asked else {
            panic!("it was not asked")
        };
        let page = desk.read().await;
        assert_eq!(page["state"], "waiting");
        assert_eq!(
            page["question"],
            json!({
                "id": Uuid::from(id),
                "question": "Write it down?",
                "recommendation": "Write it down.",
            })
        );
        let path = format!("/api/v1/questions/{}/answer", Uuid::from(id));
        let no = r#"{"choice":"no"}"#;
        let answer = desk.app.ask("POST", &path, &desk.cookie, no).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let page = desk.read().await;
        assert_eq!(
            (&page["state"], &page["question"]),
            (&json!("working"), &Value::Null)
        );
    }

    #[tokio::test]
    async fn r02_the_owner_changes_what_an_agent_may_do_in_words() {
        let desk = Desk::new().await;
        for level in ["suggest", "ask", "report", "act"] {
            let body = json!({ "permission": level }).to_string();
            let answer = desk.ask("PATCH", "", &body).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            assert_eq!(answer.body["permission"], level);
            assert_eq!(desk.read().await["permission"], level);
        }
        for odd in [r#"{"permission":4}"#, r#"{"permission":"all"}"#, "{}"] {
            assert_eq!(desk.ask("PATCH", "", odd).await.status, 400, "{odd}");
        }
        // Each change is in the log, and one that changes nothing is not.
        let act = json!({ "permission": "act" }).to_string();
        assert_eq!(desk.ask("PATCH", "", &act).await.status, 200);
        let agent = Uuid::from(desk.clara);
        let to = |from: &str, to: &str| {
            let detail = json!({ "agent": agent, "from": from, "to": to });
            ("permission_changed".to_owned(), detail)
        };
        assert_eq!(
            desk.log().await,
            [
                to("ask", "suggest"),
                to("suggest", "ask"),
                to("ask", "report"),
                to("report", "act"),
            ]
        );
    }

    /// Two pages at once. Each entry of the log begins where the one before it ended.
    #[tokio::test]
    async fn r02_two_changes_at_once_are_logged_as_they_came() {
        let desk = Desk::new().await;
        let mut first = desk.begin().await;
        let from = records::set_permission(&mut first, desk.clara, Permission::Act).await;
        assert_eq!(from.unwrap(), Some(Permission::Ask));
        let second = desk.ask("PATCH", "", r#"{"permission":"suggest"}"#);
        let save_first = async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            first.commit().await.unwrap();
        };
        let (second, ()) = tokio::join!(second, save_first);
        assert_eq!(second.body["permission"], "suggest");
        assert_eq!(desk.log().await[0].1["from"], "act");
    }

    #[tokio::test]
    async fn the_owner_pauses_an_agent_and_starts_it_again() {
        let desk = Desk::new().await;
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;
        desk.task("Test a headline", NOW).await;
        // Taken here, or it could come between the others.
        let (name, _) = stream.event().await.unwrap();
        assert_eq!(name, "task.step");
        let paused = desk.ask("POST", "/pause", "").await;
        assert_eq!(paused.status, 200, "{}", paused.body);
        assert_eq!(paused.body["state"], "paused");
        assert_eq!(paused.body["pausedAt"], "2026-12-25T10:15:00Z");
        assert_eq!(paused.body["task"]["title"], "Test a headline");
        let told = json!({ "id": Uuid::from(desk.clara) });
        assert_eq!(
            stream.event().await,
            Some(("agent.state".to_owned(), told.clone()))
        );
        let mut work = desk.begin().await;
        assert!(
            records::is_paused(&mut work, desk.clara, None)
                .await
                .unwrap()
        );
        drop(work);
        // Pressed twice, it is still paused since the first time, and logged once.
        desk.app.clock.pass(Duration::minutes(5));
        let twice = desk.ask("POST", "/pause", "").await;
        assert_eq!(twice.body["pausedAt"], "2026-12-25T10:15:00Z");

        // A start for another pause than this one is refused, and she stands still.
        let other = r#"{"pausedAt":"2026-12-25T10:14:00Z"}"#;
        let late = desk.ask("POST", "/resume", other).await;
        assert_eq!(late.status, 409);
        assert_eq!(
            late.body,
            json!({
                "type": "paused-again",
                "title": "There is a newer pause",
                "action": "Look at it again, then decide.",
            })
        );
        assert_eq!(desk.read().await["state"], "paused");

        let this = r#"{"pausedAt":"2026-12-25T10:15:00Z"}"#;
        let again = desk.ask("POST", "/resume", this).await;
        assert_eq!(again.status, 200, "{}", again.body);
        assert_eq!(
            (&again.body["state"], &again.body["pausedAt"]),
            (&json!("working"), &Value::Null)
        );
        assert_eq!(desk.ask("POST", "/resume", this).await.status, 200);
        let mut work = desk.begin().await;
        assert!(
            !records::is_paused(&mut work, desk.clara, None)
                .await
                .unwrap()
        );
        let agent = json!({ "agent": Uuid::from(desk.clara) });
        assert_eq!(
            desk.log().await,
            [
                ("agent_paused".to_owned(), agent.clone()),
                ("agent_resumed".to_owned(), agent),
            ]
        );
    }

    #[tokio::test]
    async fn r09_after_the_stop_an_agent_is_stopped() {
        let desk = Desk::new().await;
        desk.task("Test a headline", NOW).await;
        let stop = r#"{"confirm":true}"#;
        let path = "/api/v1/stop-all";
        let answer = desk.app.ask("POST", path, &desk.cookie, stop).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(desk.read().await["state"], "stopped");
        // Paused by hand it stays, whatever becomes of the stop.
        desk.ask("POST", "/pause", "").await;
        assert_eq!(desk.read().await["state"], "paused");
    }

    #[tokio::test]
    async fn an_agent_that_is_not_there_is_not_found() {
        let desk = Desk::new().await;
        for (method, path) in [
            ("GET", ""),
            ("PATCH", ""),
            ("POST", "/pause"),
            ("POST", "/resume"),
        ] {
            let path = format!("/api/v1/agents/{}{path}", Uuid::nil());
            let body = r#"{"permission":"ask","pausedAt":"2026-12-25T10:15:00Z"}"#;
            let answer = desk.app.ask(method, &path, &desk.cookie, body).await;
            assert_eq!(answer.status, 404, "{method} {path}");
            let stranger = desk.app.ask(method, &path, "", body).await;
            assert_eq!(stranger.status, 401, "{method} {path}");
        }
    }

    /// Whom a manager may change, pause or read about. No agent has a way to do so yet.
    #[tokio::test]
    async fn r10_no_manager_stands_above_an_auditor() {
        let desk = Desk::new().await;
        let mut work = desk.begin().await;
        let junior = agent(
            &mut work,
            desk.team,
            "Leo",
            "Outreach",
            Some(desk.clara),
            None,
        )
        .await;
        let stranger = agent(&mut work, desk.team, "Rosa", "Manager", None, None).await;
        let mut auditors = Vec::new();
        for role in ["Guard", "Checker", "Security reviewer", " guard\t"] {
            auditors.push(agent(&mut work, desk.team, "Iris", role, None, None).await);
        }
        work.commit().await.unwrap();
        let mut work = desk.begin().await;
        for below in [desk.clara, junior] {
            assert!(
                records::is_above(&mut work, desk.maya, below)
                    .await
                    .unwrap()
            );
        }
        let not_below = [desk.maya, stranger].into_iter().chain(auditors.clone());
        for other in not_below {
            assert!(
                !records::is_above(&mut work, desk.maya, other)
                    .await
                    .unwrap()
            );
        }
        assert!(
            !records::is_above(&mut work, desk.clara, desk.maya)
                .await
                .unwrap()
        );
        drop(work);
        // The database keeps it too, whoever writes.
        for auditor in auditors {
            let mut work = desk.begin().await;
            let error = sqlx::query("update app.agents set reports_to = $2 where id = $1")
                .bind(Uuid::from(auditor))
                .bind(Uuid::from(desk.maya))
                .execute(work.connection())
                .await
                .unwrap_err();
            assert!(
                error.to_string().contains("auditors_report_to_the_owner"),
                "{error}"
            );
        }
    }

    /// The step in the middle of which it is paused is finished, and no other begins: see
    /// `run_loop` in crates/connect/tests.
    #[tokio::test]
    async fn a_paused_agent_keeps_its_task() {
        let desk = Desk::new().await;
        let task = desk.task("Test a headline", NOW).await;
        let mut work = desk.begin().await;
        tasks::mark_step(&mut work, task, 1, 1, StepState::Doing)
            .await
            .unwrap();
        work.commit().await.unwrap();
        desk.ask("POST", "/pause", "").await;
        let path = format!("/api/v1/tasks/{}", Uuid::from(task));
        let shown = desk.app.ask("GET", &path, &desk.cookie, "").await.body;
        assert_eq!(shown["state"], "running");
        assert_eq!(shown["agent"]["id"], json!(Uuid::from(desk.clara)));
    }
}
