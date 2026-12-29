//! Undo, deadlines and running once, with a real Postgres, a service that only remembers what it
//! was told, and a clock that the test moves.
#![allow(clippy::unwrap_used)]

/// In a module, so that `just test-one gate_time` finds them.
mod gate_time {
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};

    use growthos_connect::Trouble;
    use growthos_connect::fake::Fake;
    use growthos_connect::worker::{Permissions, Services, Worker};
    use growthos_domain::gate::{Act, MoneyAct, Permission};
    use growthos_domain::{
        ActionId, AgentId, Clock, Currency, MemberId, Money, QuestionId, TeamId,
    };
    use growthos_gate::{
        self as gate, Action, Always, AlwaysFor, Answer, Became, Deadline, Decided, Earlier, Ended,
        Error, NewQuestion, NoAnswer, Outcome, Prepared, Progress, Proposer, Shown, Stands, State,
        Undone,
    };
    use growthos_runtime::records::{self, NewAgent, NewTeam};
    use growthos_store::testing::TestDatabase;
    use growthos_store::{Work, jobs};
    use serde::{Deserialize, Serialize};
    use sqlx::{AssertSqlSafe, Connection, PgConnection};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    const NOW: OffsetDateTime = datetime!(2026-12-25 10:15 UTC);
    const YES: Answer = Answer::Yes { always: false };
    const MOMENT: Duration = Duration::microseconds(1);
    const TEN: Duration = Duration::minutes(10);
    const DAY: Duration = Duration::hours(24);

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    /// Cannot be taken back.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Pay {
        to: String,
    }

    impl Action for Pay {
        const KIND: &'static str = "pay";
        const REVERSIBLE: bool = false;
        fn act(&self) -> Act {
            Act::Money(MoneyAct::Pay)
        }
        fn cost(&self) -> Money {
            eur(4_900)
        }
    }

    /// Can be taken back.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Raise {
        budget: Uuid,
        cents: i64,
        /// Not something that the gate knows about.
        channel: String,
    }

    impl Action for Raise {
        const KIND: &'static str = "raise";
        const REVERSIBLE: bool = true;
        fn act(&self) -> Act {
            Act::Money(MoneyAct::RaiseBudget {
                budget: self.budget.into(),
            })
        }
        fn cost(&self) -> Money {
            eur(self.cents)
        }
    }

    /// Moves money inside a budget. A rule may cover it.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Move {
        budget: Uuid,
        cents: i64,
    }

    impl Action for Move {
        const KIND: &'static str = "move";
        const REVERSIBLE: bool = true;
        fn act(&self) -> Act {
            Act::Money(MoneyAct::MoveInside {
                budget: self.budget.into(),
                amount: eur(self.cents),
            })
        }
        fn cost(&self) -> Money {
            eur(0)
        }
    }

    /// Ordinary, so an agent may do it alone.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Note {
        text: String,
    }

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

    fn pay() -> Pay {
        Pay {
            to: "Printer".to_owned(),
        }
    }

    fn raise() -> Raise {
        Raise {
            budget: Uuid::nil(),
            cents: 15_000,
            channel: "Search".to_owned(),
        }
    }

    fn note() -> Note {
        Note {
            text: "Keep the budget".to_owned(),
        }
    }

    fn question() -> NewQuestion<'static> {
        NewQuestion {
            question: "Raise the ad budget from €450 to €600?",
            recommendation: "Raise it.",
            why: "Search ads brought 4 of the last 6 customers.",
            cost: "€150 more a month.",
            yes: "Raise to €600",
            no: "Keep €450",
            after_yes: Decided {
                short: "Ad budget raised to €600",
                text: "Ad budget raised to €600. Clara starts now.",
            },
            after_no: Decided {
                short: "Ad budget stays at €450",
                text: "Ad budget stays at €450.",
            },
            last_time: None,
            no_answer: NoAnswer {
                text: "Clara keeps €450.",
                then: None,
            },
            deadline: Deadline::At(NOW + Duration::hours(2)),
            starts_at: None,
            filter: None,
            plan: &[],
            proof: &[],
            always: None,
        }
    }

    struct TestClock(Mutex<OffsetDateTime>);

    impl Clock for TestClock {
        fn now(&self) -> OffsetDateTime {
            *self.0.lock().unwrap()
        }
    }

    /// What the runtime knows about its agents.
    struct Staff;

    impl Permissions for Staff {
        fn of<'a>(
            &'a self,
            work: &'a mut Work,
            agent: AgentId,
        ) -> Pin<Box<dyn Future<Output = Result<Option<Permission>, Error>> + Send + 'a>> {
            Box::pin(async move {
                Ok(records::agent(work, agent)
                    .await?
                    .map(|agent| agent.permission))
            })
        }
    }

    struct Office {
        database: TestDatabase,
        owner: MemberId,
        clara: Proposer,
        clock: Arc<TestClock>,
        worker: Worker,
        pays: Arc<Fake<Pay>>,
        raises: Arc<Fake<Raise>>,
        moves: Arc<Fake<Move>>,
        notes: Arc<Fake<Note>>,
    }

    async fn office() -> Office {
        let database = TestDatabase::new().await;
        let store = database.store().clone();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let owner = Uuid::now_v7();
        sqlx::query(
            "insert into app.members (id, email, role) values ($1, 'o@example.com', 'owner')",
        )
        .bind(owner)
        .execute(work.connection())
        .await
        .unwrap();
        let team = NewTeam {
            business: None,
            name: "Marketing",
            note: None,
            health: None,
            budget: eur(45_000),
        };
        let team = records::add_team(&mut work, team).await.unwrap();
        let agent = NewAgent {
            team,
            name: "Clara",
            role: "Ads manager",
            permission: Permission::Act,
            reports_to: None,
            checker: None,
            monthly_limit: eur(5_000),
        };
        let agent = records::add_agent(&mut work, agent, NOW).await.unwrap();
        work.commit().await.unwrap();
        let clock = Arc::new(TestClock(Mutex::new(NOW)));
        let pays = Arc::new(Fake::<Pay>::default());
        let raises = Arc::new(Fake::<Raise>::default());
        let moves = Arc::new(Fake::<Move>::default());
        let notes = Arc::new(Fake::<Note>::default());
        let worker = Worker {
            store,
            workspace,
            clock: clock.clone(),
            services: Services::default()
                .does::<Pay, _>(&pays)
                .does_and_reverses::<Raise, _>(&raises)
                .does_and_reverses::<Move, _>(&moves)
                .does_and_reverses::<Note, _>(&notes),
            permissions: Arc::new(Staff),
        };
        Office {
            database,
            owner: owner.into(),
            clara: Proposer {
                agent,
                team,
                role: "Ads manager".to_owned(),
                business: None,
                permission: Permission::Act,
            },
            clock,
            worker,
            pays,
            raises,
            moves,
            notes,
        }
    }

    impl Office {
        async fn begin(&self) -> Work {
            let Worker {
                store, workspace, ..
            } = &self.worker;
            store.begin(*workspace).await.unwrap()
        }

        async fn propose<A: Action>(
            &self,
            action: &A,
            key: &str,
            asks: &NewQuestion<'_>,
        ) -> Outcome {
            let now = self.clock.now();
            let mut work = self.begin().await;
            let outcome = gate::propose(&mut work, &self.clara, action, key, Some(asks), now)
                .await
                .unwrap();
            work.commit().await.unwrap();
            outcome
        }

        async fn asked<A: Action>(
            &self,
            action: &A,
            asks: &NewQuestion<'_>,
        ) -> (ActionId, QuestionId) {
            let outcome = self.propose(action, "one", asks).await;
            let Outcome::Asked(action, question) = outcome else {
                unreachable!("it was not asked: {outcome:?}")
            };
            (action, question)
        }

        async fn answer(&self, question: QuestionId, said: Answer) -> Result<Outcome, Error> {
            let now = self.clock.now();
            let mut work = self.begin().await;
            let outcome = gate::answer(&mut work, question, self.owner, said, now).await?;
            work.commit().await?;
            Ok(outcome)
        }

        /// What the owner reads about it.
        async fn shown(&self, question: QuestionId) -> Shown {
            let now = self.clock.now();
            let mut work = self.begin().await;
            let found = gate::question(&mut work, question, now).await.unwrap();
            found.unwrap().0
        }

        async fn became(&self, question: QuestionId) -> Became {
            let became = match self.shown(question).await.state {
                State::Answered(answer) => Some(answer.became),
                State::Open | State::Expired(_) => None,
            };
            became.unwrap()
        }

        async fn undo(&self, question: QuestionId) -> Result<Undone, Error> {
            let now = self.clock.now();
            let mut work = self.begin().await;
            let undone = gate::undo(&mut work, question, self.owner, now).await?;
            work.commit().await?;
            Ok(undone)
        }

        /// Moves the clock, and lets the worker do all that is due then.
        async fn at(&self, time: OffsetDateTime) {
            *self.clock.0.lock().unwrap() = time;
            while self.worker.next().await.unwrap() {}
        }

        async fn one<T>(&self, query: &str) -> T
        where
            T: Send + Unpin + for<'r> sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
        {
            let mut work = self.begin().await;
            sqlx::query_scalar(AssertSqlSafe(query.to_owned()))
                .fetch_one(work.connection())
                .await
                .unwrap()
        }

        async fn action(&self, action: ActionId) -> String {
            let id = Uuid::from(action);
            self.one(&format!("select state from app.actions where id = '{id}'"))
                .await
        }

        async fn question(&self, question: QuestionId) -> String {
            let id = Uuid::from(question);
            self.one(&format!(
                "select state from app.questions where id = '{id}'"
            ))
            .await
        }

        async fn events(&self, action: ActionId) -> Vec<String> {
            let mut work = self.begin().await;
            sqlx::query_scalar("select event from app.audit_log where action_id = $1 order by id")
                .bind(Uuid::from(action))
                .fetch_all(work.connection())
                .await
                .unwrap()
        }

        /// Runs a command as the owner of the database.
        async fn try_tamper(&self, command: &str) -> Result<u64, sqlx::Error> {
            let mut connection = PgConnection::connect(&self.database.url()).await?;
            let done = sqlx::raw_sql(AssertSqlSafe(command.to_owned()))
                .execute(&mut connection)
                .await?;
            Ok(done.rows_affected())
        }

        async fn tamper(&self, command: &str) {
            assert!(self.try_tamper(command).await.unwrap() > 0, "{command}");
        }
    }

    #[tokio::test]
    async fn r08_a_yes_can_be_undone_for_ten_minutes() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), &question()).await;
        office.answer(question, YES).await.unwrap();
        // It cannot be taken back once it ran, so nothing happens in the meantime (F12).
        office.at(NOW + TEN - MOMENT).await;
        assert!(office.pays.calls().is_empty());
        assert_eq!(office.undo(question).await.unwrap(), Undone::Before);
        assert_eq!(office.question(question).await, "open");
        assert_eq!(office.action(action).await, "waiting");
        assert!(matches!(
            office.undo(question).await,
            Err(Error::NotAnswered)
        ));
        office.at(NOW + Duration::minutes(30)).await;
        assert!(office.pays.calls().is_empty());

        // The owner may say yes again. The 10 minutes start again as well.
        office.answer(question, YES).await.unwrap();
        office.at(NOW + Duration::minutes(40) - MOMENT).await;
        assert!(office.pays.calls().is_empty());
        office.at(NOW + Duration::minutes(40)).await;
        assert_eq!(office.pays.calls(), [pay()]);
        assert!(matches!(office.undo(question).await, Err(Error::UndoOver)));
        assert_eq!(office.action(action).await, "done");
        assert_eq!(
            office.events(action).await,
            [
                "proposed", "decided", "asked", "approved", "undone", "approved", "started", "done"
            ]
        );
    }

    #[tokio::test]
    async fn r08_a_no_can_be_undone_for_ten_minutes() {
        for (wait, undone) in [(TEN - MOMENT, true), (TEN, false)] {
            let office = office().await;
            let mut asks = question();
            asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
            let (action, question) = office.asked(&pay(), &asks).await;
            office.answer(question, Answer::No).await.unwrap();
            office.at(NOW + wait).await;
            let result = office.undo(question).await;
            assert_eq!(result.is_ok(), undone, "{result:?}");
            let state = if undone { "waiting" } else { "refused" };
            assert_eq!(office.action(action).await, state);
            let then: String = office
                .one("select state from app.actions where kind = 'note'")
                .await;
            assert_eq!(then, if undone { "proposed" } else { "refused" });
            // It is open again, so its deadline does what it said. Otherwise it was answered.
            office.at(NOW + Duration::hours(2)).await;
            assert_eq!(office.notes.calls().len(), usize::from(undone));
        }
    }

    /// Answered just before the deadline and undone just after it: nobody answered in time.
    #[tokio::test]
    async fn r07_an_undo_after_the_deadline_leaves_no_answer() {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let (_, question) = office.asked(&pay(), &asks).await;
        let end = NOW + Duration::hours(2);
        office.at(end - Duration::minutes(1)).await;
        office.answer(question, YES).await.unwrap();
        office.at(end + Duration::minutes(1)).await;
        assert_eq!(office.question(question).await, "answered");
        office.undo(question).await.unwrap();
        office.at(end + Duration::minutes(1)).await;
        assert_eq!(office.question(question).await, "expired");
        assert_eq!(office.notes.calls(), [note()]);
        office.at(end + DAY).await;
        assert!(office.pays.calls().is_empty());
    }

    #[tokio::test]
    async fn r08_undoing_what_was_done_reverses_it_once() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        assert_eq!(office.raises.calls(), [raise()]);
        let Undone::Reversing(reversal) = office.undo(question).await.unwrap() else {
            unreachable!("it was done")
        };
        // The owner changes their mind at once. It waits until the first one is really gone.
        office.answer(question, YES).await.unwrap();
        let early = gate::start::<Raise>(
            &office.worker.store,
            office.worker.workspace,
            action,
            office.clock.now(),
        )
        .await;
        assert!(matches!(early, Err(Error::TooEarly)));
        // The approval of the reversal is for nothing else.
        let as_new = gate::start::<Raise>(
            &office.worker.store,
            office.worker.workspace,
            reversal,
            office.clock.now(),
        )
        .await;
        assert!(matches!(as_new, Err(Error::Changed)));
        let as_reversal = gate::start_reversal::<Raise>(
            &office.worker.store,
            office.worker.workspace,
            action,
            office.clock.now(),
        )
        .await;
        assert!(matches!(as_reversal, Err(Error::Changed)));

        office.at(NOW + Duration::minutes(1)).await;
        assert_eq!(office.raises.reversed(), [raise()]);
        assert_eq!(office.action(reversal).await, "done");
        assert_eq!(
            office.events(reversal).await,
            ["approved", "started", "done"]
        );
        office.at(NOW + Duration::minutes(2)).await;
        assert_eq!(office.raises.calls(), [raise(), raise()]);
        assert_eq!(office.raises.reversed().len(), 1);
    }

    /// The program may be down for days. The owner was told that it is undone, so it still is.
    #[tokio::test]
    async fn r08_an_undo_does_not_become_too_old() {
        let office = office().await;
        let mut asks = question();
        asks.deadline = Deadline::None;
        let (_, question) = office.asked(&raise(), &asks).await;
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        office.undo(question).await.unwrap();
        office.at(NOW + 3 * DAY).await;
        assert_eq!(office.raises.reversed().len(), 1);
    }

    #[tokio::test]
    async fn r08_what_could_not_be_reversed_is_not_done_twice_nor_called_undone() {
        for (trouble, left) in [
            (Trouble::NotDone(()), Earlier::StillThere),
            (Trouble::Unsure(()), Earlier::Unsure),
        ] {
            let office = office().await;
            let (action, question) = office.asked(&raise(), &question()).await;
            office.answer(question, YES).await.unwrap();
            office.at(NOW).await;
            let first = office.undo(question).await.unwrap();
            // The owner says yes and undoes that as well, before the first one was taken back.
            office.answer(question, YES).await.unwrap();
            assert_eq!(office.undo(question).await.unwrap(), first);
            office.raises.answer_undo(Some(trouble));
            office.at(NOW).await;
            // A no and a yes can both be taken back, and neither undo says that it is gone.
            for said in [Answer::No, YES] {
                office.answer(question, said).await.unwrap();
                assert_eq!(office.undo(question).await.unwrap(), Undone::StillThere);
                assert_eq!(office.question(question).await, "open");
                assert_eq!(office.shown(question).await.earlier, Some(left));
            }
            // The words from before the answer would not be true for any of them.
            for said in [Answer::No, YES] {
                office.answer(question, said).await.unwrap();
                let State::Answered(answer) = office.shown(question).await.state else {
                    panic!("it was answered")
                };
                assert_eq!(answer.became, Became::Earlier(left));
                office.undo(question).await.unwrap();
            }
            office.answer(question, YES).await.unwrap();
            office.at(NOW + Duration::minutes(5)).await;
            assert_eq!(office.raises.calls().len(), 1);
            assert_eq!(office.raises.reversed().len(), 1);
            assert_eq!(office.action(action).await, "refused");
            assert_eq!(
                office.events(action).await.last().map(String::as_str),
                Some("given_up")
            );
            assert_eq!(office.undo(question).await.unwrap(), Undone::StillThere);
        }
    }

    #[tokio::test]
    async fn r08_an_undo_that_no_service_can_do_is_not_called_undone() {
        let mut office = office().await;
        let (_, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        office.undo(question).await.unwrap();
        // A new version of the program came without this service.
        office.worker.services = Services::default();
        office.at(NOW + Duration::minutes(1)).await;
        assert_eq!(
            office.shown(question).await.earlier,
            Some(Earlier::StillThere)
        );
        for said in [Answer::No, YES] {
            office.answer(question, said).await.unwrap();
            assert_eq!(
                office.became(question).await,
                Became::Earlier(Earlier::StillThere)
            );
            assert_eq!(office.undo(question).await.unwrap(), Undone::StillThere);
        }
        assert!(office.raises.reversed().is_empty());
    }

    #[tokio::test]
    async fn r08_an_undo_that_waits_for_its_team_is_not_called_done() {
        let office = office().await;
        let (_, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        office.stop().await;
        office.undo(question).await.unwrap();
        let waits = Earlier::BeingTakenBack;
        assert_eq!(office.shown(question).await.earlier, Some(waits));
        office.answer(question, Answer::No).await.unwrap();
        office.at(NOW + Duration::hours(1)).await;
        assert_eq!(office.became(question).await, Became::Earlier(waits));
        office.start_again().await;
        office.at(NOW + Duration::hours(2)).await;
        assert_eq!(office.raises.reversed().len(), 1);
        assert_eq!(office.shown(question).await.earlier, None);
        assert_eq!(
            office.became(question).await,
            Became::Counts(Progress::Next)
        );
    }

    #[tokio::test]
    async fn r08_a_second_yes_counts_while_the_first_is_taken_back() {
        let office = office().await;
        let (_, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        office.undo(question).await.unwrap();
        office.answer(question, YES).await.unwrap();
        assert_eq!(
            office.became(question).await,
            Became::Counts(Progress::Next)
        );
        office.at(NOW + Duration::minutes(5)).await;
        assert_eq!(
            office.became(question).await,
            Became::Counts(Progress::Done)
        );
        assert_eq!(office.raises.calls().len(), 2);
    }

    /// A service that did not answer in time may have done it.
    #[tokio::test]
    async fn r04_what_may_have_been_done_does_not_run_again() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.raises.answer(Some(Trouble::Unsure(())));
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        assert_eq!(office.action(action).await, "lost");
        assert_eq!(
            office.undo(question).await.unwrap(),
            Undone::Stands(Stands::Unsure)
        );
        assert!(office.answer(question, YES).await.is_err());
        office.at(NOW + Duration::hours(1)).await;
        assert_eq!(office.raises.calls().len(), 1);
    }

    /// The job of an earlier yes may come while the action runs by a later one.
    #[tokio::test]
    async fn r04_what_runs_now_is_not_called_lost() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.undo(question).await.unwrap();
        office.answer(question, YES).await.unwrap();
        let approved =
            gate::start::<Raise>(&office.worker.store, office.worker.workspace, action, NOW)
                .await
                .unwrap();
        office.at(NOW).await;
        office.at(NOW + jobs::LEASE - MOMENT).await;
        assert_eq!(office.action(action).await, "running");
        drop(approved);
        // Whoever ran it is gone.
        office.at(NOW + jobs::LEASE + Duration::minutes(1)).await;
        assert_eq!(office.action(action).await, "lost");
        // The news came late.
        let mut work = office.begin().await;
        gate::finish(&mut work, action, Ended::Done, NOW)
            .await
            .unwrap();
        assert!(
            gate::finish(&mut work, action, Ended::Done, NOW)
                .await
                .is_err()
        );
        work.commit().await.unwrap();
        assert_eq!(office.action(action).await, "done");
    }

    /// The owner takes a yes back at the moment that a worker starts the action.
    #[tokio::test]
    async fn r08_an_undo_and_a_start_at_once_do_not_both_win() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        let mut work = office.begin().await;
        let undone = gate::undo(&mut work, question, office.owner, NOW).await;
        assert_eq!(undone.unwrap(), Undone::Before);
        let save = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            work.commit().await.unwrap();
        };
        let start =
            gate::start::<Raise>(&office.worker.store, office.worker.workspace, action, NOW);
        let (started, ()) = tokio::join!(start, save);
        assert!(matches!(started, Err(Error::NotApproved)), "{started:?}");
        assert_eq!(office.action(action).await, "waiting");

        // The other way round.
        office.answer(question, YES).await.unwrap();
        let mut work = office.begin().await;
        sqlx::query("update app.actions set state = 'running', ran_at = $2 where id = $1")
            .bind(Uuid::from(action))
            .bind(NOW)
            .execute(work.connection())
            .await
            .unwrap();
        let save = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            work.commit().await.unwrap();
        };
        let (undone, ()) = tokio::join!(office.undo(question), save);
        assert_eq!(undone.unwrap(), Undone::Stands(Stands::Running));
    }

    #[tokio::test]
    async fn a_worker_does_not_wait_for_the_job_of_another() {
        let office = office().await;
        let [first, second] = [Uuid::now_v7(), Uuid::now_v7()];
        let mut work = office.begin().await;
        for id in [first, second] {
            jobs::add(&mut work, "new", &id.to_string(), id, NOW)
                .await
                .unwrap();
        }
        work.commit().await.unwrap();
        // Another worker is just taking the first one.
        let mut work = office.begin().await;
        sqlx::query("select from app.jobs where subject_id = $1 for update")
            .bind(first)
            .execute(work.connection())
            .await
            .unwrap();
        let taken = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            jobs::take(&office.worker.store, office.worker.workspace, NOW),
        )
        .await;
        assert_eq!(taken.unwrap().unwrap().unwrap().subject, second);
    }

    /// The owner can still undo the answer that made the rule.
    #[tokio::test]
    async fn f12_what_a_new_rule_lets_through_waits_ten_minutes() {
        let office = office().await;
        let budget = Uuid::now_v7();
        let mut asks = question();
        asks.last_time = Some("On 3 December you said yes.");
        asks.always = Some(Always {
            text: "Move up to €150 a month.",
            scope: AlwaysFor::Agent,
            moves: Some((budget.into(), eur(15_000))),
        });
        let (_, question) = office.asked(&Raise { budget, ..raise() }, &asks).await;
        office
            .answer(question, Answer::Yes { always: true })
            .await
            .unwrap();
        let small = Move { budget, cents: 100 };
        office.propose(&small, "two", &asks).await;
        office.at(NOW + TEN - MOMENT).await;
        assert!(office.moves.calls().is_empty());
        office.at(NOW + TEN).await;
        assert_eq!(office.moves.calls().len(), 1);
        // From then on they run at once.
        office.propose(&small, "three", &asks).await;
        office.at(NOW + TEN).await;
        assert_eq!(office.moves.calls().len(), 2);
    }

    /// The owner takes a rule back in Memory, long after the answer that made it.
    #[tokio::test]
    async fn r05_what_a_rule_let_through_does_not_run_when_the_rule_ends_first() {
        let office = office().await;
        let budget = Uuid::now_v7();
        let mut asks = question();
        asks.deadline = Deadline::None;
        asks.last_time = Some("On 3 December you said yes.");
        asks.always = Some(Always {
            text: "Move up to €150 a month.",
            scope: AlwaysFor::Agent,
            moves: Some((budget.into(), eur(15_000))),
        });
        let (_, question) = office.asked(&Raise { budget, ..raise() }, &asks).await;
        office
            .answer(question, Answer::Yes { always: true })
            .await
            .unwrap();
        let small = Move { budget, cents: 100 };
        let Outcome::Approved(moved) = office.propose(&small, "two", &asks).await else {
            unreachable!("the rule covers it")
        };
        let mut work = office.begin().await;
        let rule = gate::rules_given(&mut work).await.unwrap().remove(0);
        gate::end_rule(&mut work, rule.id, office.owner, NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        office.at(NOW + TEN).await;
        assert!(office.moves.calls().is_empty());
        assert_eq!(office.action(moved).await, "refused");
        // The agent has to ask for it again, and then the owner decides.
        assert!(matches!(
            office.propose(&small, "three", &asks).await,
            Outcome::Asked(..)
        ));
    }

    /// The question that made the rule, and a move that the rule lets through at once.
    async fn moved_by_a_rule(office: &Office) -> (QuestionId, ActionId) {
        let budget = Uuid::now_v7();
        let mut asks = question();
        asks.deadline = Deadline::None;
        asks.last_time = Some("On 3 December you said yes.");
        asks.always = Some(Always {
            text: "Move up to €150 a month.",
            scope: AlwaysFor::Agent,
            moves: Some((budget.into(), eur(15_000))),
        });
        let (_, question) = office.asked(&Raise { budget, ..raise() }, &asks).await;
        let always = Answer::Yes { always: true };
        office.answer(question, always).await.unwrap();
        let small = Move { budget, cents: 100 };
        let Outcome::Approved(moved) = office.propose(&small, "two", &asks).await else {
            unreachable!("the rule covers it")
        };
        (question, moved)
    }

    /// The rule ends in the moment in which the move starts. Whoever comes second waits, and nothing moves
    /// after the owner has read that the rule has ended.
    #[tokio::test]
    async fn r05_nothing_starts_by_a_rule_that_is_just_being_ended() {
        let office = office().await;
        let (_, moved) = moved_by_a_rule(&office).await;
        let mut work = office.begin().await;
        let rule = gate::rules_given(&mut work).await.unwrap().remove(0);
        gate::end_rule(&mut work, rule.id, office.owner, NOW)
            .await
            .unwrap();
        let later = NOW + TEN;
        let start =
            gate::start::<Move>(&office.worker.store, office.worker.workspace, moved, later);
        let save = async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            work.commit().await.unwrap();
        };
        let (started, ()) = tokio::join!(start, save);
        assert!(
            matches!(started, Err(Error::TooLate)),
            "{:?}",
            started.err()
        );
        assert_eq!(office.action(moved).await, "approved");
    }

    /// Undo on the answer in one window and Delete in Memory in another one, at once.
    #[tokio::test]
    async fn undoing_the_answer_and_ending_its_rule_do_not_block_each_other() {
        let office = office().await;
        let (question, _) = moved_by_a_rule(&office).await;
        let mut work = office.begin().await;
        let rule = gate::rules_given(&mut work).await.unwrap().remove(0);
        // Where an undo is when it has the action and not yet the rule.
        sqlx::query("select from app.actions a join app.questions q on q.action_id = a.id where q.id = $1 for update of a")
            .bind(Uuid::from(question))
            .execute(work.connection())
            .await
            .unwrap();
        let undo = async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            let undone = gate::undo(&mut work, question, office.owner, NOW).await;
            undone.unwrap();
            work.commit().await.unwrap();
        };
        let end = async {
            let mut work = office.begin().await;
            let ended = gate::end_rule(&mut work, rule.id, office.owner, NOW).await;
            work.commit().await.unwrap();
            ended.unwrap()
        };
        let ((), ended) = tokio::join!(undo, end);
        assert_eq!(ended, gate::Ending::Before);
    }

    #[tokio::test]
    async fn r08_an_undo_says_when_it_cannot() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        assert!(matches!(
            office.undo(question).await,
            Err(Error::NotAnswered)
        ));
        office.answer(question, YES).await.unwrap();
        let approved =
            gate::start::<Raise>(&office.worker.store, office.worker.workspace, action, NOW)
                .await
                .unwrap();
        assert_eq!(
            office.undo(question).await.unwrap(),
            Undone::Stands(Stands::Running)
        );
        drop(approved);
        let mut work = office.begin().await;
        gate::finish(&mut work, action, Ended::Done, NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        // If it were something that cannot be taken back, it says so instead of pretending.
        office
            .tamper("update app.actions set reversible = false")
            .await;
        assert_eq!(
            office.undo(question).await.unwrap(),
            Undone::Stands(Stands::CannotReverse)
        );
        assert_eq!(office.question(question).await, "answered");
    }

    /// The owner takes "Always do this" back. Whatever became of the action, no more money moves by
    /// it.
    #[tokio::test]
    async fn r05_an_undo_ends_the_rule_also_when_the_action_stays() {
        for why in ["still there", "unsure", "running", "cannot"] {
            let office = office().await;
            let budget = Uuid::now_v7();
            let mut asks = question();
            asks.deadline = Deadline::None;
            asks.last_time = Some("On 3 December you said yes.");
            asks.always = Some(Always {
                text: "Move up to €150 a month.",
                scope: AlwaysFor::Agent,
                moves: Some((budget.into(), eur(15_000))),
            });
            let (_, question) = office.asked(&Raise { budget, ..raise() }, &asks).await;
            let always = Answer::Yes { always: true };
            if why == "unsure" {
                office.raises.answer(Some(Trouble::Unsure(())));
            }
            if why == "still there" {
                office.answer(question, YES).await.unwrap();
                office.at(NOW).await;
                office.undo(question).await.unwrap();
                office.raises.answer_undo(Some(Trouble::NotDone(())));
                office.at(NOW).await;
            }
            office.answer(question, always).await.unwrap();
            let small = Move { budget, cents: 100 };
            let moved = office.propose(&small, "two", &asks).await;
            assert!(matches!(moved, Outcome::Approved(_)), "{why}: {moved:?}");
            office.at(NOW).await;
            let expected = match why {
                "still there" => Undone::StillThere,
                "unsure" => Undone::Stands(Stands::Unsure),
                "running" => {
                    office
                        .tamper("update app.actions set state = 'running' where state = 'done'")
                        .await;
                    Undone::Stands(Stands::Running)
                }
                _ => {
                    office
                        .tamper("update app.actions set reversible = false where state = 'done'")
                        .await;
                    Undone::Stands(Stands::CannotReverse)
                }
            };
            assert_eq!(office.undo(question).await.unwrap(), expected);
            let next = office.propose(&small, "three", &asks).await;
            assert!(matches!(next, Outcome::Asked(..)), "{why}: {next:?}");
            office.at(NOW + TEN).await;
            assert!(office.moves.calls().is_empty(), "{why}");
            let ended: i64 = office
                .one("select count(*) from app.audit_log where event = 'rule_ended'")
                .await;
            assert_eq!(ended, 1, "{why}");
        }
    }

    /// A rule made by a slip ends with the answer, and what it let through does not run.
    #[tokio::test]
    async fn r05_undoing_an_answer_ends_the_rule_that_came_with_it() {
        let office = office().await;
        let budget = Uuid::now_v7();
        let mut asks = question();
        asks.deadline = Deadline::None;
        asks.last_time = Some("On 3 December you said yes.");
        asks.always = Some(Always {
            text: "Move up to €150 a month.",
            scope: AlwaysFor::Agent,
            moves: Some((budget.into(), eur(15_000))),
        });
        let raise = Raise { budget, ..raise() };
        let (_, question) = office.asked(&raise, &asks).await;
        office
            .answer(question, Answer::Yes { always: true })
            .await
            .unwrap();
        let small = Move { budget, cents: 100 };
        let outcome = office.propose(&small, "two", &asks).await;
        let Outcome::Approved(moved) = outcome else {
            unreachable!("{outcome:?}")
        };
        office.undo(question).await.unwrap();
        assert!(matches!(
            office.propose(&small, "three", &asks).await,
            Outcome::Asked(..)
        ));
        office.at(NOW + TEN).await;
        assert!(office.moves.calls().is_empty());
        assert_eq!(office.action(moved).await, "refused");
        let again = office
            .try_tamper("update app.standing_rules set revoked_at = null")
            .await;
        assert!(again.unwrap_err().to_string().contains("stays taken back"));
    }

    #[tokio::test]
    async fn r07_at_the_deadline_what_was_said_happens() {
        for then in [None, Some(note())] {
            let office = office().await;
            let mut asks = question();
            asks.no_answer.then = then.as_ref().map(|then| Prepared::new(then).unwrap());
            let (action, question) = office.asked(&pay(), &asks).await;
            let end = NOW + Duration::hours(2);
            office.at(end - MOMENT).await;
            assert_eq!(office.question(question).await, "open");
            assert!(office.notes.calls().is_empty());
            // Not even when someone asks for it.
            let mut work = office.begin().await;
            let early = gate::expire(&mut work, question, Permission::Act, end - MOMENT).await;
            assert!(matches!(early, Err(Error::TooEarly)));
            drop(work);
            office.at(end).await;
            assert_eq!(office.question(question).await, "expired");
            assert_eq!(office.action(action).await, "refused");
            assert_eq!(office.notes.calls(), then.into_iter().collect::<Vec<_>>());
            assert_eq!(
                office.events(action).await.last().map(String::as_str),
                Some("expired")
            );
            office.at(end + 3 * DAY).await;
            assert!(office.notes.calls().len() < 2);
            assert!(office.pays.calls().is_empty());
        }
    }

    #[tokio::test]
    async fn r07_a_question_without_a_deadline_never_ends() {
        let office = office().await;
        let mut asks = question();
        asks.deadline = Deadline::None;
        let (_, question) = office.asked(&pay(), &asks).await;
        office.at(NOW + 400 * DAY).await;
        assert_eq!(office.question(question).await, "open");
        let mut work = office.begin().await;
        let ended = gate::expire(&mut work, question, Permission::Act, office.clock.now()).await;
        assert!(matches!(ended, Err(Error::TooEarly)));
    }

    /// Silence is never a yes, also when things changed since the question was asked.
    #[tokio::test]
    async fn r07_no_answer_does_only_what_was_shown_and_is_still_allowed() {
        for change in [
            // Clara must ask before everything now.
            "update app.agents set permission = 'ask'",
            r#"update app.actions set payload = '{"text":"x"}' where kind = 'note'"#,
            "update app.questions set if_no_answer = 'x'",
        ] {
            let office = office().await;
            let mut asks = question();
            asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
            let (_, question) = office.asked(&pay(), &asks).await;
            office.tamper(change).await;
            office.at(NOW + Duration::hours(3)).await;
            assert_eq!(office.question(question).await, "expired", "{change}");
            assert!(office.notes.calls().is_empty(), "{change}");
            let refused: i64 = office
                .one("select count(*) from app.actions where state = 'refused'")
                .await;
            assert_eq!(refused, 2, "{change}");
        }
    }

    #[tokio::test]
    async fn r04_a_job_that_is_delivered_twice_runs_the_action_once() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        let worker = &office.worker;
        let job = jobs::take(&worker.store, worker.workspace, NOW)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(job.kind, gate::RUN);
        // One worker has it, so no other gets it.
        let other = jobs::take(&worker.store, worker.workspace, NOW).await;
        assert_eq!(other.unwrap(), None);
        let (one, two) = tokio::join!(worker.deliver(&job), worker.deliver(&job));
        one.unwrap();
        two.unwrap();
        worker.deliver(&job).await.unwrap();
        office.at(NOW + Duration::hours(1)).await;
        assert_eq!(office.raises.calls(), [raise()]);
        assert_eq!(office.action(action).await, "done");
    }

    #[tokio::test]
    async fn r04_a_worker_that_is_gone_leaves_its_job_to_another() {
        let office = office().await;
        let (_, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        let worker = &office.worker;
        jobs::take(&worker.store, worker.workspace, NOW)
            .await
            .unwrap()
            .unwrap();
        office.at(NOW + jobs::LEASE - MOMENT).await;
        assert!(office.raises.calls().is_empty());
        office.at(NOW + jobs::LEASE).await;
        assert_eq!(office.raises.calls(), [raise()]);
    }

    #[tokio::test]
    async fn an_action_that_fails_is_not_tried_again_by_itself() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.raises.answer(Some(Trouble::NotDone(())));
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        assert_eq!(office.action(action).await, "failed");
        office.at(NOW + Duration::minutes(5)).await;
        assert_eq!(office.raises.calls().len(), 1);
        // Nothing was done, so there is nothing to reverse, and the owner may say yes again.
        assert_eq!(office.undo(question).await.unwrap(), Undone::Before);
        office.raises.answer(None);
        office.answer(question, YES).await.unwrap();
        office.at(NOW + Duration::minutes(5)).await;
        assert_eq!(office.raises.calls().len(), 2);
        assert!(office.raises.reversed().is_empty());
    }

    #[tokio::test]
    async fn an_action_that_no_service_does_is_given_up() {
        let mut office = office().await;
        office.worker.services = Services::default();
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.at(NOW).await;
        assert_eq!(office.action(action).await, "refused");
    }

    #[tokio::test]
    async fn r08_an_action_that_no_service_does_is_not_given_up_after_an_undo() {
        let mut office = office().await;
        office.worker.services = Services::default();
        let (action, question) = office.asked(&pay(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.undo(question).await.unwrap();
        // The job of the first yes comes, and the question is open.
        office.at(NOW + TEN).await;
        assert_eq!(office.action(action).await, "waiting");
        assert!(!office.events(action).await.contains(&"given_up".to_owned()));
        // The second yes has ten minutes of its own.
        office.answer(question, YES).await.unwrap();
        office.at(NOW + TEN + TEN - MOMENT).await;
        assert_eq!(office.action(action).await, "approved");
        office.at(NOW + TEN + TEN).await;
        assert_eq!(office.action(action).await, "refused");
    }

    #[tokio::test]
    async fn r08_a_second_yes_is_not_given_up_by_the_job_of_the_first() {
        let mut office = office().await;
        office.worker.services = Services::default();
        let (action, question) = office.asked(&pay(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.undo(question).await.unwrap();
        *office.clock.0.lock().unwrap() = NOW + TEN - MOMENT;
        office.answer(question, YES).await.unwrap();
        office.at(NOW + TEN).await;
        assert_eq!(office.action(action).await, "approved");
    }

    #[tokio::test]
    async fn r04_an_action_that_changed_after_the_yes_is_given_up() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office
            .tamper(r#"update app.actions set payload = '{"to":"Me"}'"#)
            .await;
        office.at(NOW + TEN).await;
        assert_eq!(office.action(action).await, "refused");
        assert!(office.pays.calls().is_empty());
    }

    /// What a careless change of the row could make of an undo.
    #[tokio::test]
    async fn r04_a_reversal_reverses_only_what_was_done() {
        let office = office().await;
        for (number, change) in [
            r#"update app.actions set payload = '{"budget":"00000000-0000-0000-0000-000000000000","cents":15000,"channel":"x"}'
                where reverses_action_id is not null"#,
            r#"update app.actions set payload = '{"budget":"00000000-0000-0000-0000-000000000000","cents":15000,"channel":"x"}'
                where reverses_action_id is null"#,
            "update app.actions set role = 'x' where reverses_action_id is not null",
        ]
        .into_iter()
        .enumerate()
        {
            *office.clock.0.lock().unwrap() = NOW;
            let outcome = office.propose(&raise(), &number.to_string(), &question()).await;
            let Outcome::Asked(_, question) = outcome else {
                unreachable!("{outcome:?}")
            };
            office.answer(question, YES).await.unwrap();
            office.at(NOW).await;
            office.undo(question).await.unwrap();
            office.tamper(change).await;
            office.at(NOW).await;
            assert!(office.raises.reversed().is_empty(), "{change}");
        }
    }

    #[tokio::test]
    async fn r04_a_yes_that_became_too_old_is_asked_again() {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let (action, first) = office.asked(&pay(), &asks).await;
        office.answer(first, YES).await.unwrap();
        // Nothing worked for a day.
        let late = NOW + DAY;
        office.at(late).await;
        assert!(office.pays.calls().is_empty());
        assert_eq!(office.action(action).await, "waiting");
        let second: Uuid = office
            .one("select id from app.questions where replaced_at is null")
            .await;
        let second = QuestionId::from(second);
        assert_ne!(first, second);
        // It is the same question, with as long to answer it.
        let same: bool = office
            .one(
                "select count(distinct (question, recommendation, why, cost_text, yes_label,
                        no_label, if_no_answer, no_answer_action_id, expires_at - asked_at)) = 1
                    and count(*) = 2 from app.questions",
            )
            .await;
        assert!(same);
        // The first one is over, and there are never two that count.
        let two = office
            .try_tamper("update app.questions set replaced_at = null")
            .await;
        assert!(
            two.unwrap_err()
                .to_string()
                .contains("questions_one_counts")
        );
        assert!(matches!(
            office.answer(first, YES).await,
            Err(Error::Unknown)
        ));
        assert!(matches!(office.undo(first).await, Err(Error::Unknown)));
        // Proposing it again finds the new question.
        assert_eq!(
            office.propose(&pay(), "one", &asks).await,
            Outcome::Asked(action, second)
        );
        office.answer(second, YES).await.unwrap();
        assert!(matches!(office.undo(first).await, Err(Error::Unknown)));
        office.at(late + TEN).await;
        assert_eq!(office.pays.calls(), [pay()]);
        assert!(office.notes.calls().is_empty());
    }

    #[tokio::test]
    async fn r04_what_changed_after_the_yes_is_not_asked_again() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.tamper("update app.questions set why = 'x'").await;
        office.at(NOW + DAY).await;
        assert_eq!(office.action(action).await, "refused");
        let asked: i64 = office.one("select count(*) from app.questions").await;
        assert_eq!(asked, 1);
    }

    #[tokio::test]
    async fn r07_a_question_that_is_asked_again_has_a_deadline_again() {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let (action, first) = office.asked(&pay(), &asks).await;
        office.answer(first, YES).await.unwrap();
        let late = NOW + DAY;
        office.at(late).await;
        office.at(late + Duration::hours(2) - MOMENT).await;
        assert!(office.notes.calls().is_empty());
        office.at(late + Duration::hours(2)).await;
        assert_eq!(office.notes.calls(), [note()]);
        assert_eq!(office.action(action).await, "refused");
        assert!(office.pays.calls().is_empty());
    }

    #[tokio::test]
    async fn f13_an_action_that_is_due_in_three_days_runs_in_three_days() {
        for (late, runs) in [(Duration::ZERO, true), (DAY - MOMENT, true), (DAY, false)] {
            let office = office().await;
            let start = NOW + 3 * DAY;
            let mut asks = question();
            asks.starts_at = Some(start);
            let (_, question) = office.asked(&raise(), &asks).await;
            office.answer(question, YES).await.unwrap();
            office.at(start - MOMENT).await;
            assert!(office.raises.calls().is_empty());
            office.at(start + late).await;
            assert_eq!(office.raises.calls().len(), usize::from(runs), "{late}");
            if !runs {
                // The time it named to start is over, so a new yes does not name it either.
                let starts_at: Option<OffsetDateTime> = office
                    .one("select starts_at from app.questions where replaced_at is null")
                    .await;
                assert_eq!(starts_at, None);
            }
        }
    }

    /// There is no question to ask again, so the policy decides again.
    #[tokio::test]
    async fn f13_what_an_agent_may_do_alone_is_decided_again_when_it_is_late() {
        for (permission, runs) in [("act", true), ("ask", false)] {
            let office = office().await;
            let outcome = office.propose(&note(), "one", &question()).await;
            let Outcome::Approved(action) = outcome else {
                unreachable!("{outcome:?}")
            };
            office
                .tamper(&format!(
                    "update app.agents set permission = '{permission}'"
                ))
                .await;
            office.at(NOW + DAY).await;
            assert_eq!(office.notes.calls().len(), usize::from(runs));
            let state = if runs { "done" } else { "refused" };
            assert_eq!(office.action(action).await, state);
        }
    }

    /// Decided twice, but moved once.
    #[tokio::test]
    async fn r05_a_move_that_is_decided_again_counts_once() {
        let office = office().await;
        let budget = Uuid::now_v7();
        let mut asks = question();
        asks.deadline = Deadline::None;
        asks.last_time = Some("On 3 December you said yes.");
        asks.always = Some(Always {
            text: "Move up to €150 a month.",
            scope: AlwaysFor::Agent,
            moves: Some((budget.into(), eur(15_000))),
        });
        let (_, question) = office.asked(&Raise { budget, ..raise() }, &asks).await;
        office
            .answer(question, Answer::Yes { always: true })
            .await
            .unwrap();
        let move_ = |cents| Move { budget, cents };
        let first = office.propose(&move_(10_000), "two", &asks).await;
        assert!(matches!(first, Outcome::Approved(_)));
        // The rule is new, so the yes counts from ten minutes later, and for a day.
        office.at(NOW + TEN + DAY).await;
        let approvals: i64 = office
            .one("select count(*) from app.approvals where given_by = 'rule'")
            .await;
        assert_eq!(approvals, 2);
        assert_eq!(office.moves.calls(), [move_(10_000)]);
        let second = office.propose(&move_(5_000), "three", &asks).await;
        assert!(matches!(second, Outcome::Approved(_)));
        let third = office.propose(&move_(1), "four", &asks).await;
        assert!(matches!(third, Outcome::Asked(..)));
    }

    /// A yes that is not too old is not asked again.
    #[tokio::test]
    async fn f13_a_yes_that_counts_stays() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), &question()).await;
        office.answer(question, YES).await.unwrap();
        let mut work = office.begin().await;
        let end = NOW + DAY - MOMENT;
        let again = gate::ask_again(&mut work, action, Permission::Act, end).await;
        assert!(matches!(again, Err(Error::NotApproved)));
    }

    #[tokio::test]
    async fn a_job_for_a_newer_program_waits() {
        let office = office().await;
        let mut work = office.begin().await;
        jobs::add(&mut work, "new", "new", Uuid::now_v7(), NOW)
            .await
            .unwrap();
        // The same key adds nothing.
        jobs::add(&mut work, "new", "new", Uuid::now_v7(), NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        office.at(NOW).await;
        let waits: bool = office
            .one("select count(*) = 1 and bool_and(done_at is null) from app.jobs")
            .await;
        assert!(waits);
    }

    async fn teams(work: &mut Work) -> Vec<TeamId> {
        let teams = records::teams(work).await.unwrap();
        teams.into_iter().map(|team| team.id).collect()
    }

    impl Office {
        /// Whether this agent may do something that needs no question.
        async fn may_act(&self, who: &Proposer) -> bool {
            let mut work = self.begin().await;
            let key = Uuid::now_v7().to_string();
            let now = self.clock.now();
            let outcome = gate::propose(&mut work, who, &note(), &key, None, now)
                .await
                .unwrap();
            work.commit().await.unwrap();
            matches!(outcome, Outcome::Approved(_))
        }

        async fn stop(&self) {
            let now = self.clock.now();
            let mut work = self.begin().await;
            gate::stop_all(&mut work, self.owner, now).await.unwrap();
            work.commit().await.unwrap();
            let mut work = self.begin().await;
            gate::refuse_approved(&mut work, now).await.unwrap();
            work.commit().await.unwrap();
        }

        async fn start_again(&self) {
            self.start_team(&self.clara).await;
        }

        /// Starts the team of this agent.
        async fn start_team(&self, of: &Proposer) {
            let mut work = self.begin().await;
            let now = self.clock.now();
            let teams = teams(&mut work).await;
            if let Some(stop) = gate::last_stop(&mut work).await.unwrap() {
                gate::start_team(&mut work, of.team, &teams, stop.at, self.owner, now)
                    .await
                    .unwrap();
            }
            work.commit().await.unwrap();
        }

        /// Bruno, who is in another team than Clara.
        async fn seller(&self) -> Proposer {
            let mut work = self.begin().await;
            let team = NewTeam {
                business: None,
                name: "Sales",
                note: None,
                health: None,
                budget: eur(0),
            };
            let sales = records::add_team(&mut work, team).await.unwrap();
            let agent = NewAgent {
                team: sales,
                name: "Bruno",
                role: "Seller",
                permission: Permission::Act,
                reports_to: None,
                checker: None,
                monthly_limit: eur(0),
            };
            let bruno = records::add_agent(&mut work, agent, NOW).await.unwrap();
            work.commit().await.unwrap();
            Proposer {
                agent: bruno,
                team: sales,
                ..self.clara.clone()
            }
        }

        async fn open_question(&self) -> QuestionId {
            let id: Uuid = self
                .one("select id from app.questions where state = 'open' and replaced_at is null")
                .await;
            id.into()
        }
    }

    #[tokio::test]
    async fn r09_after_a_stop_what_was_approved_is_refused_and_asked_again() {
        let office = office().await;
        let start = NOW + Duration::minutes(30);
        let mut asks = question();
        asks.starts_at = Some(start);
        let (action, first) = office.asked(&raise(), &asks).await;
        office.answer(first, YES).await.unwrap();
        let outcome = office.propose(&note(), "alone", &asks).await;
        let Outcome::Approved(alone) = outcome else {
            unreachable!("{outcome:?}")
        };
        office.stop().await;
        for id in [action, alone] {
            assert_eq!(office.action(id).await, "refused");
            let events = office.events(id).await;
            assert_eq!(events.last().map(String::as_str), Some("stopped"));
        }
        office.at(start).await;
        assert!(office.raises.calls().is_empty() && office.notes.calls().is_empty());

        office.start_again().await;
        office.at(start + Duration::minutes(1)).await;
        assert!(office.raises.calls().is_empty() && office.notes.calls().is_empty());
        // What the agent wanted to do alone does not come back by itself.
        assert_eq!(office.action(alone).await, "refused");
        let second = office.open_question().await;
        assert_ne!(first, second);
        office.answer(second, YES).await.unwrap();
        office.at(start + Duration::minutes(1)).await;
        assert_eq!(office.raises.calls(), [raise()]);
        // Starting it a second time changes nothing.
        office.start_again().await;
        assert_eq!(office.action(action).await, "done");
    }

    /// Between the stop and the moment when it is sure.
    #[tokio::test]
    async fn r09_what_no_service_does_is_stopped_and_not_given_up() {
        let mut office = office().await;
        office.worker.services = Services::default();
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        let mut work = office.begin().await;
        gate::stop_all(&mut work, office.owner, NOW).await.unwrap();
        work.commit().await.unwrap();
        office.at(NOW + TEN).await;
        assert_eq!(office.action(action).await, "approved");
        let mut work = office.begin().await;
        gate::refuse_approved(&mut work, NOW + TEN).await.unwrap();
        work.commit().await.unwrap();
        office.start_again().await;
        // Starting the team asks again.
        assert_ne!(office.open_question().await, question);
    }

    #[tokio::test]
    async fn r09_starting_a_team_changes_nothing_for_the_others() {
        let office = office().await;
        let bruno = office.seller().await;
        let mut asks = question();
        asks.starts_at = Some(NOW + Duration::minutes(30));
        let mut asked = Vec::new();
        for (who, key) in [(&office.clara, "clara"), (&bruno, "bruno")] {
            let mut work = office.begin().await;
            let outcome = gate::propose(&mut work, who, &raise(), key, Some(&asks), NOW).await;
            work.commit().await.unwrap();
            let Ok(Outcome::Asked(action, question)) = outcome else {
                unreachable!("{outcome:?}")
            };
            office.answer(question, YES).await.unwrap();
            asked.push(action);
        }
        let states =
            async || [office.action(asked[0]).await, office.action(asked[1]).await].join(" ");
        assert_eq!(states().await, "approved approved");
        office.stop().await;
        assert_eq!(states().await, "refused refused");
        office.start_team(&bruno).await;
        assert_eq!(states().await, "refused waiting");
        office
            .answer(office.open_question().await, YES)
            .await
            .unwrap();
        assert_eq!(states().await, "refused approved");
        office.start_team(&office.clara).await;
        assert_eq!(states().await, "waiting approved");
    }

    /// What the owner would be asked is not what they were shown before.
    #[tokio::test]
    async fn r09_what_was_changed_during_a_stop_is_not_asked_again() {
        let office = office().await;
        let (action, question) = office.asked(&raise(), &question()).await;
        office.answer(question, YES).await.unwrap();
        office.stop().await;
        office.tamper("update app.questions set why = 'x'").await;
        office.start_again().await;
        assert_eq!(office.action(action).await, "refused");
        let asked: i64 = office.one("select count(*) from app.questions").await;
        assert_eq!(asked, 1);
    }

    #[tokio::test]
    async fn r09_while_stopped_nothing_is_approved() {
        let office = office().await;
        let (action, question_id) = office.asked(&raise(), &question()).await;
        office.stop().await;
        for (key, asks) in [("a", question()), ("b", question())] {
            let outcome = office.propose(&note(), key, &asks).await;
            assert!(matches!(outcome, Outcome::Refused(_)), "{outcome:?}");
        }
        let outcome = office.propose(&pay(), "c", &question()).await;
        assert!(matches!(outcome, Outcome::Refused(_)), "{outcome:?}");
        // The question that waited still waits. A yes could not do what it says.
        assert!(matches!(
            office.answer(question_id, YES).await,
            Err(Error::Stopped)
        ));
        assert_eq!(office.question(question_id).await, "open");
        assert_eq!(office.action(action).await, "waiting");
        assert!(office.answer(question_id, Answer::No).await.is_ok());
    }

    /// The part after the stop may fail or be late. The stop itself is enough.
    #[tokio::test]
    async fn r09_the_stop_holds_before_anything_is_refused() {
        let office = office().await;
        let (action, first) = office.asked(&raise(), &question()).await;
        office.answer(first, YES).await.unwrap();
        let mut work = office.begin().await;
        gate::stop_all(&mut work, office.owner, NOW).await.unwrap();
        work.commit().await.unwrap();
        office.at(NOW).await;
        assert_eq!(office.action(action).await, "approved");
        let mut work = office.begin().await;
        let again = gate::ask_again(&mut work, action, Permission::Act, NOW + 2 * DAY).await;
        assert!(matches!(again, Err(Error::Stopped)));
        drop(work);
        assert!(office.raises.calls().is_empty());
        // Nor does it run without a new yes when the team starts.
        office.start_again().await;
        office.at(NOW + Duration::minutes(1)).await;
        assert!(office.raises.calls().is_empty());
        assert_ne!(office.open_question().await, first);
    }

    #[tokio::test]
    async fn r09_a_stop_that_is_not_sure_yet_does_not_say_that_a_yes_goes_on() {
        let office = office().await;
        let mut asks = question();
        asks.starts_at = Some(NOW + Duration::hours(1));
        let (_, question) = office.asked(&pay(), &asks).await;
        office.answer(question, YES).await.unwrap();
        let State::Answered(answer) = office.shown(question).await.state else {
            panic!("it was answered")
        };
        assert_eq!(answer.starts_at, asks.starts_at);
        let mut work = office.begin().await;
        gate::stop_all(&mut work, office.owner, NOW).await.unwrap();
        work.commit().await.unwrap();
        assert_eq!(office.became(question).await, Became::Stopped);
        // Asked again, it starts when it can, and no longer names the time that is over.
        office.start_again().await;
        let again = office.open_question().await;
        office.answer(again, YES).await.unwrap();
        let State::Answered(answer) = office.shown(again).await.state else {
            panic!("it was answered")
        };
        assert_eq!(answer.became, Became::Counts(Progress::Next));
        assert_eq!(answer.starts_at, None);
    }

    #[tokio::test]
    async fn r09_a_question_stays_open_past_its_deadline_until_the_team_starts() {
        for pressed_again in [false, true] {
            stays_open_until_the_start(pressed_again).await;
        }
    }

    async fn stays_open_until_the_start(pressed_again: bool) {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let (_, question) = office.asked(&pay(), &asks).await;
        office.stop().await;
        office.at(NOW + Duration::hours(3)).await;
        assert_eq!(office.question(question).await, "open");
        // The page says so too.
        assert_eq!(office.shown(question).await.state, State::Open);
        let yes = office.answer(question, YES).await;
        assert!(matches!(yes, Err(Error::Stopped)));
        if pressed_again {
            office.stop().await;
        }
        // The owner could not say yes, so it does not simply run now. It is asked again.
        office.start_again().await;
        let started = NOW + Duration::hours(3);
        office.at(started + Duration::minutes(1)).await;
        assert!(office.notes.calls().is_empty());
        let again = office.open_question().await;
        assert_ne!(again, question);
        office.at(started + Duration::hours(3)).await;
        assert_eq!(office.question(again).await, "expired");
        assert_eq!(office.notes.calls(), [note()]);
    }

    #[tokio::test]
    async fn r09_a_no_is_taken_while_stopped_also_past_the_deadline() {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let (action, question) = office.asked(&pay(), &asks).await;
        office.stop().await;
        office.at(NOW + Duration::hours(3)).await;
        office.answer(question, Answer::No).await.unwrap();
        assert_eq!(office.action(action).await, "refused");
        office.start_again().await;
        office.at(NOW + DAY).await;
        assert!(office.notes.calls().is_empty() && office.pays.calls().is_empty());
    }

    /// The answer is asked again, so nobody could undo the rule that came with it.
    #[tokio::test]
    async fn r08_a_rule_that_could_still_be_undone_ends_when_its_question_is_asked_again() {
        for (after, ends) in [(TEN - MOMENT, true), (TEN, false)] {
            let office = office().await;
            let budget = Uuid::now_v7();
            let mut asks = question();
            asks.deadline = Deadline::None;
            asks.last_time = Some("On 3 December you said yes.");
            asks.always = Some(Always {
                text: "Move up to €150 a month.",
                scope: AlwaysFor::Agent,
                moves: Some((budget.into(), eur(15_000))),
            });
            let (_, question) = office.asked(&Raise { budget, ..raise() }, &asks).await;
            let always = Answer::Yes { always: true };
            office.answer(question, always).await.unwrap();
            office.stop().await;
            *office.clock.0.lock().unwrap() = NOW + after;
            office.start_again().await;
            let act = Move { budget, cents: 100 };
            let outcome = office.propose(&act, "move", &asks).await;
            assert_eq!(matches!(outcome, Outcome::Asked(..)), ends, "{after}");
        }
    }

    /// Whatever may give a yes or use one waits while a stop is at work.
    #[tokio::test]
    async fn r09_nothing_is_decided_while_a_stop_is_at_work() {
        let act = Permission::Act;
        for what in ["propose", "answer", "undo", "expire", "ask_again", "start"] {
            // One each, because a call that is given up still waits in the database.
            let office = office().await;
            let (action, question) = office.asked(&pay(), &question()).await;
            let mut stop = office.begin().await;
            sqlx::query(
            "select pg_advisory_xact_lock(hashtextextended('stop ' || app.current_workspace(), 0))",
        )
        .execute(stop.connection())
        .await
        .unwrap();
            let mut work = office.begin().await;
            let work = &mut work;
            let calling = async {
                match what {
                    "propose" => {
                        let act = note();
                        let new = gate::propose(work, &office.clara, &act, "n", None, NOW);
                        new.await.map(drop)
                    }
                    "answer" => {
                        let no = gate::answer(work, question, office.owner, Answer::No, NOW);
                        no.await.map(drop)
                    }
                    "undo" => gate::undo(work, question, office.owner, NOW)
                        .await
                        .map(drop),
                    "expire" => gate::expire(work, question, act, NOW).await.map(drop),
                    "ask_again" => gate::ask_again(work, action, act, NOW).await.map(drop),
                    _ => gate::start::<Pay>(
                        &office.worker.store,
                        office.worker.workspace,
                        action,
                        NOW,
                    )
                    .await
                    .map(drop),
                }
            };
            let waited = tokio::time::timeout(std::time::Duration::from_millis(300), calling);
            assert!(waited.await.is_err(), "{what} did not wait");
        }
    }

    /// The last thing that the owner pressed counts, also when a start before it is still at it.
    #[tokio::test]
    async fn r09_a_start_does_not_lift_a_stop_that_was_pressed_after_it() {
        for other_team_first in [false, true] {
            let office = office().await;
            let bruno = office.seller().await;
            office.stop().await;
            if other_team_first {
                office.start_team(&bruno).await;
            }
            // Something is just being decided, so the start has to wait for it.
            let mut slow = office.begin().await;
            sqlx::query("select pg_advisory_xact_lock_shared(hashtextextended('stop ' || app.current_workspace(), 0))")
                .execute(slow.connection())
                .await
                .unwrap();
            let stop = async {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                gate::stop_all(&mut slow, office.owner, NOW).await.unwrap();
                slow.commit().await.unwrap();
            };
            tokio::join!(office.start_again(), stop);
            // Nor does the log say that the team was started.
            let starts: i64 = office
                .one("select count(*) from app.audit_log where event = 'started_team'")
                .await;
            assert_eq!(starts, i64::from(other_team_first));
            assert!(!office.may_act(&office.clara).await && !office.may_act(&bruno).await);
        }
    }

    /// The same with a start that has done everything and is not saved yet.
    #[tokio::test]
    async fn r09_a_stop_counts_while_a_start_is_being_saved() {
        let office = office().await;
        office.stop().await;
        let mut start = office.begin().await;
        let teams = teams(&mut start).await;
        let clara = office.clara.team;
        gate::start_team(&mut start, clara, &teams, NOW, office.owner, NOW)
            .await
            .unwrap();
        // It waits for nobody.
        let mut stop = office.begin().await;
        gate::stop_all(&mut stop, office.owner, NOW).await.unwrap();
        stop.commit().await.unwrap();
        start.commit().await.unwrap();
        assert!(!office.may_act(&office.clara).await);
    }

    /// The clock of the machine was wrong when an earlier stop was pressed.
    #[tokio::test]
    async fn r09_a_new_stop_counts_whatever_the_clock_says() {
        let office = office().await;
        office.stop().await;
        office
            .tamper("update app.stops set id = 'ffffffff-ffff-7fff-bfff-ffffffffffff', stopped_at = '2030-01-01'")
            .await;
        office.start_again().await;
        assert!(office.may_act(&office.clara).await);
        office.stop().await;
        assert!(!office.may_act(&office.clara).await);
    }

    #[tokio::test]
    async fn r09_a_stop_is_over_when_every_team_works_again() {
        let office = office().await;
        office.stop().await;
        // Made during the stop, so it stands still like all others.
        let bruno = office.seller().await;
        assert!(!office.may_act(&bruno).await);
        office.start_again().await;
        assert!(!office.may_act(&bruno).await);
        office.start_team(&bruno).await;
        // Made after it.
        let another = office.seller().await;
        assert!(office.may_act(&another).await);
        let mut work = office.begin().await;
        assert!(gate::last_stop(&mut work).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn r09_a_stop_is_settled_when_nothing_is_being_started_any_more() {
        let office = office().await;
        let mut slow = office.begin().await;
        gate::propose(&mut slow, &office.clara, &note(), "slow", None, NOW)
            .await
            .unwrap();
        let mut work = office.begin().await;
        gate::stop_all(&mut work, office.owner, NOW).await.unwrap();
        work.commit().await.unwrap();
        // It gives up after a while instead of holding up everything else.
        let mut work = office.begin().await;
        assert!(gate::refuse_approved(&mut work, NOW).await.is_err());
        drop(work);
        let mut work = office.begin().await;
        let stop = gate::last_stop(&mut work).await.unwrap().unwrap();
        assert!(!stop.settled);
        drop(work);
        slow.commit().await.unwrap();
        let mut work = office.begin().await;
        gate::refuse_approved(&mut work, NOW).await.unwrap();
        let stop = gate::last_stop(&mut work).await.unwrap().unwrap();
        assert!(stop.settled);
    }

    #[tokio::test]
    async fn r09_undo_works_while_stopped_and_reversing_waits() {
        // Not run yet: it is simply open again, and the stop has nothing more to ask.
        let office = office().await;
        let (action, question_id) = office.asked(&pay(), &question()).await;
        office.answer(question_id, YES).await.unwrap();
        office.stop().await;
        assert_eq!(office.undo(question_id).await.unwrap(), Undone::Before);
        assert_eq!(office.action(action).await, "waiting");
        office.start_again().await;
        assert_eq!(office.open_question().await, question_id);

        // Run already: it is taken back when the team starts. The undo before the stop as well.
        for undo_first in [true, false] {
            let office = self::office().await;
            let (_, question_id) = office.asked(&raise(), &question()).await;
            office.answer(question_id, YES).await.unwrap();
            office.at(NOW).await;
            if undo_first {
                office.undo(question_id).await.unwrap();
                office.stop().await;
            } else {
                office.stop().await;
                office.undo(question_id).await.unwrap();
            }
            office.at(NOW + Duration::minutes(5)).await;
            assert!(office.raises.reversed().is_empty());
            office.start_again().await;
            office.at(NOW + Duration::minutes(6)).await;
            assert_eq!(office.raises.reversed().len(), 1);
        }
    }

    #[tokio::test]
    async fn r09_teams_start_one_at_a_time_and_can_be_stopped_again() {
        let office = office().await;
        let bruno = office.seller().await;
        // The start of a team without a stop does nothing.
        office.start_again().await;
        assert!(office.may_act(&office.clara).await);
        office.stop().await;
        assert!(!office.may_act(&office.clara).await && !office.may_act(&bruno).await);
        // Pressed twice, one start is enough.
        office.stop().await;
        office.start_again().await;
        assert!(office.may_act(&office.clara).await && !office.may_act(&bruno).await);
        // Pressed after a start, everything stands still again.
        office.stop().await;
        assert!(!office.may_act(&office.clara).await && !office.may_act(&bruno).await);
        let pressed: Vec<String> = {
            let mut work = office.begin().await;
            sqlx::query_scalar("select event from app.audit_log where actor = 'owner' order by id")
                .fetch_all(work.connection())
                .await
                .unwrap()
        };
        assert_eq!(
            pressed,
            ["stopped_all", "stopped_all", "started_team", "stopped_all"]
        );
    }

    /// What is being approved or started at the moment of the stop is refused as well, or it had
    /// started before the owner was told that everything is stopped.
    #[tokio::test]
    async fn r09_nothing_slips_through_at_the_moment_of_the_stop() {
        let office = office().await;
        // An agent is about to have something approved. It looked before the stop.
        let mut slow = office.begin().await;
        let outcome = gate::propose(&mut slow, &office.clara, &note(), "slow", None, NOW).await;
        let Ok(Outcome::Approved(action)) = outcome else {
            unreachable!("{outcome:?}")
        };
        let save = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            slow.commit().await.unwrap();
        };
        tokio::join!(office.stop(), save);
        assert_eq!(office.action(action).await, "refused");
        office.at(NOW).await;
        assert!(office.notes.calls().is_empty());
        office.start_again().await;

        // The owner's own yes is just being saved.
        let (action, question) = office.asked(&raise(), &question()).await;
        let mut slow = office.begin().await;
        gate::answer(&mut slow, question, office.owner, YES, NOW)
            .await
            .unwrap();
        let save = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            slow.commit().await.unwrap();
        };
        tokio::join!(office.stop(), save);
        assert_eq!(office.action(action).await, "refused");
    }

    #[tokio::test]
    async fn r09_what_runs_already_finishes_and_is_written_down() {
        let office = office().await;
        let outcome = office.propose(&note(), "one", &question()).await;
        let Outcome::Approved(action) = outcome else {
            unreachable!("{outcome:?}")
        };
        let approved =
            gate::start::<Note>(&office.worker.store, office.worker.workspace, action, NOW)
                .await
                .unwrap();
        office.stop().await;
        let mut work = office.begin().await;
        assert_eq!(gate::busy(&mut work).await.unwrap(), [office.clara.agent]);
        drop(approved);
        gate::finish(&mut work, action, Ended::Done, NOW)
            .await
            .unwrap();
        assert!(gate::busy(&mut work).await.unwrap().is_empty());
        work.commit().await.unwrap();
        assert_eq!(office.action(action).await, "done");
    }
}
