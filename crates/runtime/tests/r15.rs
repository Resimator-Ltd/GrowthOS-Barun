//! R-15: no task is done without proof. Against a real Postgres.
#![allow(clippy::unwrap_used)]

/// In a module, so that `just test-one r15` finds them.
mod r15 {
    use growthos_domain::gate::Permission;
    use growthos_domain::{AgentId, Currency, Money, TaskId};
    use growthos_runtime::records::{self, NewAgent, NewTeam};
    use growthos_runtime::tasks::{self, Change, NewStep, NewTask, Proof, State, Step, StepState};
    use growthos_store::testing::TestDatabase;
    use growthos_store::{Error, Work};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    const START: OffsetDateTime = datetime!(2026-12-25 07:20 UTC);
    const LATER: OffsetDateTime = datetime!(2026-12-25 08:05 UTC);
    const LAST: OffsetDateTime = datetime!(2026-12-25 08:10 UTC);

    const EVERY_STATE: [State; 5] = [
        State::Running,
        State::Waiting,
        State::Done,
        State::Failed,
        State::SentBack,
    ];

    fn eur(cents: i64) -> Money {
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
            fetched_at: LATER,
        }
    }

    fn link() -> Proof {
        Proof::Link {
            label: "Test report, 214 of 214 passing".to_owned(),
            url: "https://example.com/report".to_owned(),
        }
    }

    fn picture(alt_text: &str) -> Proof {
        Proof::Picture {
            alt_text: alt_text.to_owned(),
            url: "https://example.com/invoice.png".to_owned(),
        }
    }

    fn failed() -> Change<'static> {
        Change::Fail {
            why: "3 of 40 scanned invoices still fail",
        }
    }

    fn sent_back() -> Change<'static> {
        Change::SendBack {
            text: "Test with Swedish invoices too.",
        }
    }

    /// By the checker of the task.
    fn finish() -> Change<'static> {
        Change::Finish {
            by: Uuid::nil().into(),
        }
    }

    async fn go(
        work: &mut Work,
        id: TaskId,
        round: i32,
        change: Change<'_>,
        now: OffsetDateTime,
    ) -> Result<(), Error> {
        let checker = tasks::task(work, id).await?.map(|task| task.checker);
        let change = match (change, checker) {
            (Change::Finish { .. }, Some(by)) => Change::Finish { by },
            (Change::Return { text, .. }, Some(by)) => Change::Return { by, text },
            (change, _) => change,
        };
        tasks::change(work, id, round, change, now).await
    }

    async fn agent(work: &mut Work, name: &str, checker: Option<AgentId>) -> AgentId {
        let team = NewTeam {
            business: None,
            name: "Product",
            note: None,
            health: None,
            budget: eur(0),
        };
        let team = records::add_team(work, team).await.unwrap();
        let new = NewAgent {
            team,
            name,
            role: "Developer",
            permission: Permission::Ask,
            reports_to: None,
            checker,
            monthly_limit: eur(5_000),
        };
        records::add_agent(work, new, START).await.unwrap()
    }

    fn new_task(agent: AgentId) -> NewTask<'static> {
        NewTask {
            agent,
            business: None,
            kind: "fixing",
            title: "Fix the PDF import for scanned invoices",
            why: "Three customers reported it this week.",
            steps: &[
                NewStep {
                    text: "Read the 3 customer reports",
                    who: "Erik",
                },
                NewStep {
                    text: "Ship to customers",
                    who: "Erik, after Maya checks",
                },
            ],
        }
    }

    async fn running(work: &mut Work) -> TaskId {
        let maya = agent(work, "Maya", None).await;
        let erik = agent(work, "Erik", Some(maya)).await;
        tasks::start(work, new_task(erik), START).await.unwrap()
    }

    /// A running task that was brought to `state` the way the journey goes.
    async fn in_state(work: &mut Work, state: State) -> TaskId {
        let id = running(work).await;
        let changes: &[Change<'_>] = match state {
            State::Running => &[],
            State::Waiting => &[Change::Wait],
            State::Done => &[finish()],
            State::Failed => &[failed()],
            State::SentBack => &[finish(), sent_back()],
        };
        tasks::prove(work, id, 1, &number()).await.unwrap();
        every_step(work, id).await;
        for change in changes {
            go(work, id, 1, *change, LATER).await.unwrap();
        }
        id
    }

    async fn every_step(work: &mut Work, id: TaskId) {
        for position in [1, 2] {
            tasks::finish_step(work, id, 1, position, "It works")
                .await
                .unwrap();
        }
    }

    async fn state(work: &mut Work, id: TaskId) -> State {
        tasks::task(work, id).await.unwrap().unwrap().state
    }

    /// Postgres names the constraint that refused, so a test cannot pass for another reason.
    fn refused_by(result: Result<impl std::fmt::Debug, Error>) -> String {
        match result {
            Err(Error::Database(error)) => named(error),
            other => format!("{other:?}"),
        }
    }

    fn named(error: sqlx::Error) -> String {
        let text = error.to_string();
        error
            .into_database_error()
            .and_then(|error| error.constraint().map(str::to_owned))
            .unwrap_or(text)
    }

    /// Runs one statement by itself, past the program, and says what refused it.
    async fn past_the_program(work: &mut Work, statement: &str, id: TaskId) -> String {
        sqlx::query("savepoint before")
            .execute(work.connection())
            .await
            .unwrap();
        let result = sqlx::query(sqlx::AssertSqlSafe(statement.to_owned()))
            .bind(Uuid::from(id))
            .execute(work.connection())
            .await;
        sqlx::query("rollback to savepoint before")
            .execute(work.connection())
            .await
            .unwrap();
        match result {
            Ok(done) => format!("changed {}", done.rows_affected()),
            Err(error) => named(error),
        }
    }

    #[tokio::test]
    async fn r15_a_task_without_proof_cannot_become_done() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        let other = running(&mut work).await;
        // The proof of another task proves nothing here.
        tasks::prove(&mut work, other, 1, &number()).await.unwrap();
        work.commit().await.unwrap();

        let mut work = store.begin(workspace).await.unwrap();
        assert_eq!(
            refused_by(go(&mut work, id, 1, finish(), LATER).await),
            "done_needs_proof"
        );
        drop(work);
        let mut work = store.begin(workspace).await.unwrap();
        assert_eq!(state(&mut work, id).await, State::Running);
    }

    #[tokio::test]
    async fn r15_the_database_refuses_done_without_proof_by_itself() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        assert_eq!(
            past_the_program(
                &mut work,
                "update app.tasks set state = 'done', finished_at = now() where id = $1",
                id
            )
            .await,
            "done_needs_proof"
        );
        assert_eq!(
            past_the_program(
                &mut work,
                "insert into app.tasks (id, kind, agent_id, title, why, state, checker_id, started_at,
                                        finished_at)
                 select gen_random_uuid(), kind, agent_id, title, why, 'done', checker_id, now(), now()
                   from app.tasks where id = $1",
                id
            )
            .await,
            "a_task_begins_running"
        );
    }

    /// Also not by whoever owns the tables, such as a later migration.
    #[tokio::test]
    async fn r15_proof_is_never_changed_or_taken_away() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::Done).await;
        let change = "update app.task_proof set value = '41 of 40' where task_id = $1";
        let take = "delete from app.task_proof where task_id = $1";
        for statement in [change, take] {
            let refused = past_the_program(&mut work, statement, id).await;
            assert!(refused.contains("permission denied"), "{refused}");
        }
        sqlx::query("reset role")
            .execute(work.connection())
            .await
            .unwrap();
        for statement in [change, take] {
            let refused = past_the_program(&mut work, statement, id).await;
            assert!(refused.contains("proof is never changed"), "{refused}");
        }
        let refused = sqlx::query("truncate app.task_proof")
            .execute(work.connection())
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("proof is never changed"),
            "{refused}"
        );
    }

    #[tokio::test]
    async fn r15_proof_that_shows_nothing_is_refused() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        work.commit().await.unwrap();

        let a_number = |value: &str, label: &str, source: &str| Proof::Number {
            value: value.to_owned(),
            label: label.to_owned(),
            source: source.to_owned(),
            fetched_at: LATER,
        };
        let a_link = |label: &str, url: &str| Proof::Link {
            label: label.to_owned(),
            url: url.to_owned(),
        };
        for (proof, by) in [
            // Without words for a screen reader.
            (picture(""), "proof_is_whole"),
            (picture(" \u{a0}\n"), "proof_is_whole"),
            (a_number("all", "invoices", "Test report"), "proof_is_whole"),
            (a_number("40", " ", "Test report"), "proof_is_whole"),
            (a_number("40", "invoices", ""), "proof_is_whole"),
            (a_link("", "https://example.com"), "proof_is_whole"),
            (a_link("Report", ""), "task_proof_url_check"),
            (
                a_link("Report", "javascript:alert(1)"),
                "task_proof_url_check",
            ),
            (
                a_link("Report", "http://example.com"),
                "task_proof_url_check",
            ),
        ] {
            let mut work = store.begin(workspace).await.unwrap();
            assert_eq!(
                refused_by(tasks::prove(&mut work, id, 1, &proof).await),
                by,
                "{proof:?}"
            );
        }
        let mut work = store.begin(workspace).await.unwrap();
        for (kind, column) in [
            ("number", "fetched_at"),
            ("picture", "alt_text"),
            ("picture", "url"),
        ] {
            let statement = format!(
                "insert into app.task_proof
                   (id, task_id, round, kind, value, label, source, fetched_at, url, alt_text)
                 select gen_random_uuid(), id, 1, '{kind}', '40', 'invoices', 'Report', at, url, alt
                   from (select id, {at} as at, {url} as url, {alt} as alt
                           from app.tasks where id = $1) t",
                at = if column == "fetched_at" {
                    "null::timestamptz"
                } else {
                    "now()"
                },
                url = if column == "url" {
                    "null"
                } else {
                    "'https://example.com'"
                },
                alt = if column == "alt_text" {
                    "null"
                } else {
                    "'words'"
                },
            );
            assert_eq!(
                past_the_program(&mut work, &statement, id).await,
                "proof_is_whole",
                "{kind} without {column}"
            );
        }
    }

    #[tokio::test]
    async fn r15_a_done_task_shows_its_steps_and_its_proof() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        // Its open steps are its own.
        running(&mut work).await;
        let id = running(&mut work).await;
        for proof in [number(), link(), picture("One scanned invoice")] {
            tasks::prove(&mut work, id, 1, &proof).await.unwrap();
        }
        every_step(&mut work, id).await;
        go(&mut work, id, 1, finish(), LATER).await.unwrap();
        work.commit().await.unwrap();

        let mut work = store.begin(workspace).await.unwrap();
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        assert_eq!(task.state, State::Done);
        assert_eq!(task.title, "Fix the PDF import for scanned invoices");
        assert_eq!(task.why, "Three customers reported it this week.");
        assert_eq!(task.started_at, START);
        assert_eq!(task.finished_at, Some(LATER));
        assert_eq!(task.sent_back_at, None);
        assert_eq!(task.remark, None);
        assert_eq!((task.ai_cost, task.worked), (eur(0), Duration::ZERO));
        assert_ne!(task.agent, task.checker);
        assert_eq!(
            records::agent(&mut work, task.checker)
                .await
                .unwrap()
                .unwrap()
                .name,
            "Maya"
        );
        assert_eq!(
            task.steps,
            [
                Step {
                    position: 1,
                    text: "Read the 3 customer reports".to_owned(),
                    who: "Erik".to_owned(),
                    state: StepState::Done,
                    found: Some("It works".to_owned()),
                    action: None,
                    earlier: None,
                    proposals: 0,
                },
                Step {
                    position: 2,
                    text: "Ship to customers".to_owned(),
                    who: "Erik, after Maya checks".to_owned(),
                    state: StepState::Done,
                    found: Some("It works".to_owned()),
                    action: None,
                    earlier: None,
                    proposals: 0,
                },
            ]
        );
        assert_eq!(
            task.proof,
            [number(), link(), picture("One scanned invoice")]
        );
    }

    /// Every state against every other one, written past the program.
    #[tokio::test]
    async fn r15_a_task_only_goes_the_way_of_its_journey() {
        const WAYS: [(State, State); 9] = [
            (State::Running, State::Waiting),
            (State::Running, State::Done),
            (State::Running, State::Failed),
            (State::Waiting, State::Running),
            (State::Running, State::SentBack),
            (State::Done, State::SentBack),
            (State::SentBack, State::Done),
            (State::SentBack, State::Running),
            (State::Failed, State::Running),
        ];
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        for from in EVERY_STATE {
            let id = in_state(&mut work, from).await;
            for to in EVERY_STATE.into_iter().filter(|to| *to != from) {
                let (word, finished, back) = match to {
                    State::Running => ("running", "null", "null"),
                    State::Waiting => ("waiting", "null", "null"),
                    State::Done => ("done", "now()", "null"),
                    State::Failed => ("failed", "now()", "null"),
                    State::SentBack => ("sent_back", "now()", "now()"),
                };
                let statement = format!(
                    "update app.tasks set state = '{word}', finished_at = {finished},
                            sent_back_at = {back}, remark = 'A word',
                            checked_by = case when '{word}' = 'done' then checker_id end,
                            sent_back_by = case when '{word}' = 'sent_back' and state = 'running'
                                             then checker_id end
                      where id = $1"
                );
                let expected = if WAYS.contains(&(from, to)) {
                    "changed 1"
                } else {
                    "a_task_goes_its_way"
                };
                assert_eq!(
                    past_the_program(&mut work, &statement, id).await,
                    expected,
                    "{from:?} to {to:?}"
                );
            }
        }
    }

    #[tokio::test]
    async fn r15_work_that_starts_again_needs_new_proof() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for before in [State::SentBack, State::Failed] {
            let mut work = store.begin(workspace).await.unwrap();
            let id = in_state(&mut work, before).await;
            go(&mut work, id, 1, Change::GoOn, LAST).await.unwrap();
            let task = tasks::task(&mut work, id).await.unwrap().unwrap();
            assert_eq!(task.state, State::Running);
            assert_eq!(task.proof, []);
            assert_eq!(task.round, 2);
            assert_eq!(task.finished_at, None);
            assert!(task.remark.is_some(), "what was wrong is still known");
            // The page still says "Sent back by you at 10:10" while the work goes on.
            let sent_back = (before == State::SentBack).then_some(LATER);
            assert_eq!(task.sent_back_at, sent_back);
            work.commit().await.unwrap();

            let mut work = store.begin(workspace).await.unwrap();
            assert_eq!(
                refused_by(go(&mut work, id, 2, finish(), LAST).await),
                "done_needs_proof",
                "{before:?}"
            );
            drop(work);
            // What the earlier try comes with too late counts for nothing.
            let mut work = store.begin(workspace).await.unwrap();
            assert!(matches!(
                tasks::prove(&mut work, id, 1, &link()).await,
                Err(Error::Database(sqlx::Error::RowNotFound))
            ));
            drop(work);
            let mut work = store.begin(workspace).await.unwrap();
            let late = "insert into app.task_proof (id, task_id, round, kind, label, url)
                        values (gen_random_uuid(), $1, 1, 'link', 'A', 'https://example.com')";
            assert_eq!(
                past_the_program(&mut work, late, id).await,
                "proof_is_for_running_work"
            );
            drop(work);
            let mut work = store.begin(workspace).await.unwrap();
            tasks::prove(&mut work, id, 2, &link()).await.unwrap();
            go(&mut work, id, 2, finish(), LAST).await.unwrap();
            let task = tasks::task(&mut work, id).await.unwrap().unwrap();
            assert_eq!((task.state, task.remark), (State::Done, None));
            assert_eq!(task.sent_back_at, None);
            assert_eq!(task.proof, [link()]);
        }
    }

    /// Waiting for the owner is a pause, not a new try.
    #[tokio::test]
    async fn r15_waiting_keeps_the_proof() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::Waiting).await;
        for change in [Change::GoOn, finish()] {
            go(&mut work, id, 1, change, LATER).await.unwrap();
        }
        assert_eq!(state(&mut work, id).await, State::Done);
    }

    /// Nobody can turn back the try, or say later that the task was another one.
    #[tokio::test]
    async fn r15_what_was_asked_for_stays() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        for column in ["round = 2", "title = 'Other'", "checker_id = null"] {
            let statement = format!("update app.tasks set {column} where id = $1");
            let refused = past_the_program(&mut work, &statement, id).await;
            assert!(refused.contains("permission denied"), "{column}: {refused}");
        }
        let refused = past_the_program(&mut work, "delete from app.tasks where id = $1", id).await;
        assert!(refused.contains("permission denied"), "{refused}");
    }

    #[tokio::test]
    async fn r15_a_state_comes_with_its_time_and_its_reason() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        for (from, values, by) in [
            (
                State::Running,
                "state = 'done', checked_by = checker_id",
                "over_has_a_time",
            ),
            (
                State::Running,
                "state = 'waiting', finished_at = now()",
                "over_has_a_time",
            ),
            (
                State::Done,
                "state = 'sent_back', remark = 'Again'",
                "sent_back_has_a_time",
            ),
            (State::Done, "sent_back_at = now()", "what_happened_stays"),
            (State::SentBack, "state = 'done'", "sent_back_has_a_time"),
            (
                State::Done,
                "finished_at = '2020-01-01'",
                "what_happened_stays",
            ),
            (State::Done, "remark = 'Bad'", "what_happened_stays"),
            (
                State::Running,
                "state = 'failed', remark = 'Bad', finished_at = now(), sent_back_at = now()",
                "sent_back_has_a_time",
            ),
            (
                State::Running,
                "state = 'failed', finished_at = now()",
                "what_was_wrong_is_said",
            ),
            (
                State::Done,
                "state = 'sent_back', sent_back_at = now()",
                "what_was_wrong_is_said",
            ),
        ] {
            let id = in_state(&mut work, from).await;
            let statement = format!("update app.tasks set {values} where id = $1");
            assert_eq!(
                past_the_program(&mut work, &statement, id).await,
                by,
                "{values}"
            );
        }
    }

    #[tokio::test]
    async fn r15_a_task_says_what_and_why() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for (title, why, by) in [
            (" ", "Because", "tasks_title_check"),
            ("Fix it", "", "tasks_why_check"),
        ] {
            let mut work = store.begin(workspace).await.unwrap();
            let maya = agent(&mut work, "Maya", None).await;
            let erik = agent(&mut work, "Erik", Some(maya)).await;
            let new = NewTask {
                title,
                why,
                ..new_task(erik)
            };
            assert_eq!(refused_by(tasks::start(&mut work, new, START).await), by);
        }
    }

    /// Every change against every state. An agent that finishes late does not take back what the owner
    /// sent back.
    #[tokio::test]
    async fn r15_a_change_starts_only_where_it_belongs() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        for (change, from, to) in [
            (Change::Wait, &[State::Running][..], State::Waiting),
            (
                Change::GoOn,
                &[State::Waiting, State::Failed, State::SentBack],
                State::Running,
            ),
            (finish(), &[State::Running], State::Done),
            (failed(), &[State::Running], State::Failed),
            (
                Change::Return {
                    by: Uuid::nil().into(),
                    text: "The numbers do not add up",
                },
                &[State::Running],
                State::SentBack,
            ),
            (sent_back(), &[State::Done], State::SentBack),
            (Change::TakeBack, &[State::SentBack], State::Done),
        ] {
            for start in EVERY_STATE {
                let id = in_state(&mut work, start).await;
                let before = tasks::task(&mut work, id).await.unwrap().unwrap();
                let changed = go(&mut work, id, 1, change, LAST).await;
                let after = tasks::task(&mut work, id).await.unwrap().unwrap();
                if from.contains(&start) {
                    changed.unwrap();
                    assert_eq!(after.state, to, "{change:?} from {start:?}");
                } else {
                    assert!(
                        matches!(changed, Err(Error::Database(sqlx::Error::RowNotFound))),
                        "{change:?} from {start:?}: {changed:?}"
                    );
                    assert_eq!(after, before);
                }
            }
        }
    }

    /// Written past the program too: nobody but the checker says that work is good, or sends it back
    /// before it is done.
    #[tokio::test]
    async fn r15_only_the_checker_says_that_it_is_done() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::Running).await;
        let done = "state = 'done', finished_at = now()";
        let back = "state = 'sent_back', remark = 'No', finished_at = now(), sent_back_at = now()";
        for (from, values, by) in [
            (State::Running, done.to_owned(), "done_is_checked"),
            (
                State::Running,
                format!("{done}, checked_by = agent_id"),
                "done_is_checked",
            ),
            (State::Running, back.to_owned(), "a_task_goes_its_way"),
            (
                State::Running,
                format!("{back}, sent_back_by = agent_id"),
                "only_the_checker_sends_back",
            ),
            (
                State::Done,
                format!("{back}, sent_back_by = checker_id"),
                "a_task_goes_its_way",
            ),
            (
                State::Running,
                "checked_by = checker_id".to_owned(),
                "what_happened_stays",
            ),
            (
                State::Running,
                "state = 'failed', remark = 'No', finished_at = now(), checked_by = agent_id"
                    .to_owned(),
                "only_the_checker_checks",
            ),
        ] {
            let id = in_state(&mut work, from).await;
            let statement = format!("update app.tasks set {values} where id = $1");
            assert_eq!(
                past_the_program(&mut work, &statement, id).await,
                by,
                "{values}"
            );
        }
        let agent = tasks::task(&mut work, id).await.unwrap().unwrap().agent;
        let own = tasks::change(&mut work, id, 1, Change::Finish { by: agent }, LATER).await;
        let refused = refused_by(own);
        assert!(refused.contains("check"), "{refused}");
    }

    /// The owner undoes only what the owner did.
    #[tokio::test]
    async fn r15_what_the_checker_sent_back_is_not_taken_back() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::Running).await;
        let checker = tasks::task(&mut work, id).await.unwrap().unwrap().checker;
        let text = "The numbers do not add up";
        let back = Change::Return { by: checker, text };
        tasks::change(&mut work, id, 1, back, LATER).await.unwrap();
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        assert_eq!(task.remark.as_deref(), Some(text));
        assert_eq!((task.sent_back_by, task.returned), (Some(checker), 1));
        assert_eq!(task.owner_said, None);
        let mut running = in_state(&mut work, State::Running).await;
        let back = Change::Return { by: checker, text };
        assert!(
            tasks::change(&mut work, running, 1, back, LATER)
                .await
                .is_err(),
            "the checker of another task"
        );
        drop(work);
        let mut work = store.begin(workspace).await.unwrap();
        running = in_state(&mut work, State::Running).await;
        for next in [Change::Return { by: checker, text }, Change::GoOn] {
            go(&mut work, running, 1, next, LATER).await.unwrap();
        }
        for (values, by) in [
            ("sent_back_by = null", "what_happened_stays"),
            ("owner_said = 'More'", "what_happened_stays"),
            (
                "state = 'waiting', sent_back_at = null",
                "only_the_checker_sends_back",
            ),
        ] {
            let statement = format!("update app.tasks set {values} where id = $1");
            assert_eq!(
                past_the_program(&mut work, &statement, running).await,
                by,
                "{values}"
            );
        }
        tasks::prove(&mut work, running, 2, &link()).await.unwrap();
        go(&mut work, running, 2, finish(), LAST).await.unwrap();
        let task = tasks::task(&mut work, running).await.unwrap().unwrap();
        assert_eq!((task.returned, task.sent_back_by), (0, None));
        let id = in_state(&mut work, State::Running).await;
        go(
            &mut work,
            id,
            1,
            Change::Return { by: checker, text },
            LATER,
        )
        .await
        .unwrap();
        assert_eq!(
            past_the_program(
                &mut work,
                "update app.tasks set state = 'done', checked_by = checker_id, sent_back_at = null,
                        sent_back_by = null where id = $1",
                id
            )
            .await,
            "a_task_goes_its_way"
        );
        assert_eq!(
            refused_by(go(&mut work, id, 1, Change::TakeBack, LAST).await),
            "a_task_goes_its_way"
        );
    }

    /// What an earlier try still says after the next one began is refused.
    #[tokio::test]
    async fn r15_an_earlier_try_changes_nothing_any_more() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::SentBack).await;
        go(&mut work, id, 1, Change::GoOn, LAST).await.unwrap();
        tasks::prove(&mut work, id, 2, &link()).await.unwrap();
        let before = tasks::task(&mut work, id).await.unwrap().unwrap();
        let late = [
            go(&mut work, id, 1, finish(), LAST).await,
            go(&mut work, id, 1, failed(), LAST).await,
            go(&mut work, id, 1, Change::Wait, LAST).await,
            tasks::prove(&mut work, id, 1, &link()).await,
            tasks::mark_step(&mut work, id, 1, 1, StepState::Next).await,
            tasks::finish_step(&mut work, id, 1, 1, "Late").await,
            tasks::reopen(&mut work, id, 1, 1).await,
            tasks::at_work(&mut work, id, 1, None, LATER).await,
            tasks::asked(&mut work, id, 1, 1, Uuid::now_v7().into(), false).await,
        ];
        for late in late {
            assert!(
                matches!(late, Err(Error::Database(sqlx::Error::RowNotFound))),
                "{late:?}"
            );
        }
        assert_eq!(tasks::task(&mut work, id).await.unwrap().unwrap(), before);
    }

    /// What a function reads after this stays true until it is saved.
    #[tokio::test]
    async fn r15_nobody_else_changes_a_task_that_is_held() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        work.commit().await.unwrap();
        let mut holds = store.begin(workspace).await.unwrap();
        tasks::hold(&mut holds, id, 1).await.unwrap();
        let mut other = store.begin(workspace).await.unwrap();
        sqlx::query("set local lock_timeout = '200ms'")
            .execute(other.connection())
            .await
            .unwrap();
        let error = tasks::hold(&mut other, id, 1).await.unwrap_err();
        assert!(error.to_string().contains("lock timeout"), "{error}");
    }

    /// Nobody works on what is over, and a step that is done says what it found.
    #[tokio::test]
    async fn r15_what_is_over_is_not_worked_on() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        for state in State::ALL {
            let id = in_state(&mut work, state).await;
            let statement = "update app.tasks set at_work = agent_id where id = $1";
            let expected = if matches!(state, State::Running | State::SentBack) {
                "changed 1"
            } else {
                "only_open_work_is_worked_on"
            };
            assert_eq!(
                past_the_program(&mut work, statement, id).await,
                expected,
                "{state:?}"
            );
        }
        let id = running(&mut work).await;
        let done = "update app.task_steps set state = 'done' where task_id = $1";
        assert_eq!(
            past_the_program(&mut work, done, id).await,
            "a_done_step_found_something"
        );
    }

    /// The steps before it keep what they found. What it asked for may have been done, so that stays.
    #[tokio::test]
    async fn r15_a_step_that_is_done_again_forgets_what_it_found() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        let (agent, action) = (Uuid::from(task.agent), Uuid::now_v7());
        sqlx::query(
            "insert into app.actions (id, agent_id, team_id, role, class, kind, payload, cost_cents,
                                      currency, reversible, idempotency_key, state)
             select $1, id, team_id, role, 'other', 'note', '{}', 0, 'EUR', true, 'a', 'waiting'
               from app.agents where id = $2",
        )
        .bind(action)
        .bind(agent)
        .execute(work.connection())
        .await
        .unwrap();
        for position in 1..=2 {
            tasks::asked(&mut work, id, 1, position, action.into(), false)
                .await
                .unwrap();
        }
        every_step(&mut work, id).await;
        let before = tasks::task(&mut work, id).await.unwrap().unwrap().steps;
        assert_eq!(before[1].action, Some(action.into()));
        assert_eq!(before[1].proposals, 1);
        tasks::reopen(&mut work, id, 1, 2).await.unwrap();
        let after = tasks::task(&mut work, id).await.unwrap().unwrap().steps;
        assert_eq!(after[0], before[0]);
        let next = Step {
            state: StepState::Next,
            found: None,
            proposals: 0,
            ..before[1].clone()
        };
        assert_eq!(after[1], next);
    }

    /// The next try has to know it, also when the one between failed.
    #[tokio::test]
    async fn r15_what_the_owner_asked_for_is_known_until_it_is_done() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::SentBack).await;
        let said = Some("Test with Swedish invoices too.".to_owned());
        for (round, next) in [(1, Change::GoOn), (2, failed()), (2, Change::GoOn)] {
            go(&mut work, id, round, next, LAST).await.unwrap();
            let task = tasks::task(&mut work, id).await.unwrap().unwrap();
            assert_eq!(task.owner_said, said, "{next:?}");
        }
        tasks::prove(&mut work, id, 3, &link()).await.unwrap();
        go(&mut work, id, 3, finish(), LAST).await.unwrap();
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        assert_eq!(task.owner_said, None);
    }

    #[tokio::test]
    async fn r15_a_task_with_an_open_step_is_not_done() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for open in [StepState::Doing, StepState::Next] {
            let mut work = store.begin(workspace).await.unwrap();
            let id = in_state(&mut work, State::Running).await;
            tasks::mark_step(&mut work, id, 1, 2, open).await.unwrap();
            assert_eq!(
                refused_by(go(&mut work, id, 1, finish(), LATER).await),
                "done_needs_every_step"
            );
        }
    }

    #[tokio::test]
    async fn r15_a_step_changes_only_while_the_task_runs() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for state in EVERY_STATE {
            let mut work = store.begin(workspace).await.unwrap();
            let id = in_state(&mut work, state).await;
            let add = "insert into app.task_steps (id, task_id, position, text, who)
                       values (gen_random_uuid(), $1, 3, 'One more', 'Erik')";
            let added = past_the_program(&mut work, add, id).await;
            let marked = tasks::mark_step(&mut work, id, 1, 1, StepState::Doing).await;
            if state == State::Running {
                assert_eq!(added, "changed 1");
                marked.unwrap();
            } else {
                assert_eq!(added, "steps_are_for_running_work", "{state:?}");
                assert_eq!(
                    refused_by(marked),
                    "steps_are_for_running_work",
                    "{state:?}"
                );
            }
        }
    }

    /// Proof that is being given, or a step that is being done, holds the task where it is, so
    /// neither slips in after the end.
    #[tokio::test]
    async fn r15_a_task_does_not_end_while_it_is_worked_on() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for step in [false, true] {
            let mut work = store.begin(workspace).await.unwrap();
            let id = running(&mut work).await;
            work.commit().await.unwrap();

            let mut doing = store.begin(workspace).await.unwrap();
            if step {
                tasks::mark_step(&mut doing, id, 1, 1, StepState::Doing)
                    .await
                    .unwrap();
            } else {
                tasks::prove(&mut doing, id, 1, &link()).await.unwrap();
            }
            let mut ending = store.begin(workspace).await.unwrap();
            sqlx::query("set local lock_timeout = '100ms'")
                .execute(ending.connection())
                .await
                .unwrap();
            let Err(Error::Database(error)) = go(&mut ending, id, 1, failed(), LATER).await else {
                panic!("it did not wait, step: {step}");
            };
            assert!(error.to_string().contains("lock timeout"), "{error}");
        }
    }

    #[tokio::test]
    async fn r15_sending_back_says_why_and_can_be_undone() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::Done).await;
        work.commit().await.unwrap();

        let mut work = store.begin(workspace).await.unwrap();
        let empty = Change::SendBack { text: " " };
        assert_eq!(
            refused_by(go(&mut work, id, 1, empty, LAST).await),
            "tasks_owner_said_check"
        );
        drop(work);

        let mut work = store.begin(workspace).await.unwrap();
        go(&mut work, id, 1, sent_back(), LAST).await.unwrap();
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        assert_eq!(task.state, State::SentBack);
        assert_eq!(
            task.remark.as_deref(),
            Some("Test with Swedish invoices too.")
        );
        assert_eq!(task.sent_back_at, Some(LAST));
        go(&mut work, id, 1, Change::TakeBack, LAST).await.unwrap();
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        assert_eq!((task.state, task.remark), (State::Done, None));
        assert_eq!((task.finished_at, task.sent_back_at), (Some(LATER), None));
        assert_eq!(task.proof, [number()]);
    }

    #[tokio::test]
    async fn r15_a_change_that_is_already_so_changes_nothing() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = in_state(&mut work, State::Done).await;
        let again = go(&mut work, id, 1, finish(), LAST).await;
        assert!(matches!(
            again,
            Err(Error::Database(sqlx::Error::RowNotFound))
        ));
        let task = tasks::task(&mut work, id).await.unwrap().unwrap();
        assert_eq!(task.finished_at, Some(LATER));
    }

    #[tokio::test]
    async fn r15_proof_is_only_given_while_the_task_runs() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for state in EVERY_STATE {
            let mut work = store.begin(workspace).await.unwrap();
            let id = in_state(&mut work, state).await;
            let given = tasks::prove(&mut work, id, 1, &link()).await;
            if state == State::Running {
                given.unwrap();
            } else {
                assert_eq!(refused_by(given), "proof_is_for_running_work", "{state:?}");
            }
        }
    }

    /// Nobody else would look at the proof.
    #[tokio::test]
    async fn r15_work_without_another_agent_to_check_it_does_not_start() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let alone = agent(&mut work, "Erik", None).await;
        let started = tasks::start(&mut work, new_task(alone), START).await;
        let Err(Error::Database(error)) = started else {
            panic!("{started:?}");
        };
        assert!(error.to_string().contains("checker_id"), "{error}");
        drop(work);

        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        assert_eq!(
            past_the_program(
                &mut work,
                "insert into app.tasks (id, kind, agent_id, title, why, checker_id, started_at)
                 select gen_random_uuid(), kind, agent_id, title, why, agent_id, now()
                   from app.tasks where id = $1",
                id
            )
            .await,
            "tasks_check"
        );
    }

    #[tokio::test]
    async fn r15_one_step_at_a_time() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        tasks::mark_step(&mut work, id, 1, 1, StepState::Doing)
            .await
            .unwrap();
        assert_eq!(
            refused_by(tasks::mark_step(&mut work, id, 1, 2, StepState::Doing).await),
            "one_step_at_a_time"
        );
        drop(work);
        let mut work = store.begin(workspace).await.unwrap();
        let id = running(&mut work).await;
        let missing = tasks::mark_step(&mut work, id, 1, 3, StepState::Doing).await;
        assert!(matches!(
            missing,
            Err(Error::Database(sqlx::Error::RowNotFound))
        ));
    }

    #[tokio::test]
    async fn r15_another_workspace_sees_and_changes_nothing() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let one = store.create_workspace("One").await.unwrap();
        let two = store.create_workspace("Two").await.unwrap();
        let mut work = store.begin(one).await.unwrap();
        let id = running(&mut work).await;
        tasks::prove(&mut work, id, 1, &number()).await.unwrap();
        work.commit().await.unwrap();

        let mut work = store.begin(two).await.unwrap();
        assert_eq!(tasks::task(&mut work, id).await.unwrap(), None);
        let changed = go(&mut work, id, 1, finish(), LATER).await;
        let marked = tasks::mark_step(&mut work, id, 1, 1, StepState::Next).await;
        let proved = tasks::prove(&mut work, id, 1, &link()).await;
        for refused in [changed, marked, proved] {
            assert!(matches!(
                refused,
                Err(Error::Database(sqlx::Error::RowNotFound))
            ));
        }
    }
}
