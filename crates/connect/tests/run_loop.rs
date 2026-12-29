//! The run loop with a real Postgres, an agent that says what the test tells it, and a clock that the
//! test moves.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

/// In a module, so that `just test-one run_loop` finds them.
mod run_loop {
    use std::collections::VecDeque;
    use std::pin::Pin;
    use std::sync::{Arc, Mutex};

    use growthos_connect::Trouble;
    use growthos_connect::fake::Fake;
    use growthos_connect::worker::{Permissions, Services, Worker};
    use growthos_domain::gate::{Act, MoneyAct, Permission};
    use growthos_domain::{
        AgentId, BusinessId, Clock, Currency, MemberId, Money, QuestionId, TaskId, TeamId,
        WorkspaceId,
    };
    use growthos_gate::{
        self as gate, Action, Answer, Deadline, Decided, End, NewQuestion, NoAnswer as Silence,
        Outcome, Proposer,
    };
    use growthos_runtime::records::{self, NewAgent, NewBusiness, NewTeam, Running, Stage};
    use growthos_runtime::run::{self, NoAnswer, Runner, Stepped, Thinks, Verdict, Wish};
    use growthos_runtime::tasks::{self, Change, NewStep, NewTask, Proof, State, StepState, Task};
    use growthos_store::testing::TestDatabase;
    use growthos_store::{Work, jobs};
    use serde::{Deserialize, Serialize};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use tokio::sync::Notify;
    use uuid::Uuid;

    const NOW: OffsetDateTime = datetime!(2026-12-25 09:20 UTC);
    const YES: Answer = Answer::Yes { always: false };
    const TEN: Duration = Duration::minutes(10);
    /// When the owner can no longer undo an answer, and the task was looked at since.
    const FINAL: Duration = Duration::seconds(11 * 60 + 30);
    const HALF: Duration = Duration::seconds(30);
    const SECOND: Duration = Duration::seconds(1);

    type Later<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    /// Always needs the owner.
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

    /// Needs the owner, and can be taken back.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Swap;

    impl Action for Swap {
        const KIND: &'static str = "swap";
        const REVERSIBLE: bool = true;
        fn act(&self) -> Act {
            Act::Message
        }
        fn cost(&self) -> Money {
            eur(0)
        }
    }

    /// The agent may do this alone.
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    struct Note {
        text: String,
    }

    impl Action for Note {
        const KIND: &'static str = "note";
        const REVERSIBLE: bool = false;
        fn act(&self) -> Act {
            Act::Ordinary("note".to_owned())
        }
        fn cost(&self) -> Money {
            eur(0)
        }
    }

    const QUESTION: NewQuestion<'static> = NewQuestion {
        question: "Pay €49 for the scans?",
        recommendation: "Pay €49.",
        why: "The tests need them.",
        cost: "€49, once.",
        yes: "Pay €49",
        no: "Do not pay",
        after_yes: Decided {
            short: "Scans for €49",
            text: "The scans are ordered.",
        },
        after_no: Decided {
            short: "No scans",
            text: "Nothing is paid.",
        },
        last_time: None,
        no_answer: Silence {
            text: "nothing is paid.",
            then: None,
        },
        deadline: Deadline::At(datetime!(2026-12-27 09:20 UTC)),
        starts_at: None,
        filter: None,
        plan: &[],
        proof: &[],
        always: None,
    };

    struct Wants<A>(A, Option<NewQuestion<'static>>);

    impl<A: Action + Send + Sync> Wish for Wants<A> {
        fn propose<'a>(
            &'a self,
            work: &'a mut Work,
            from: &'a Proposer,
            key: &'a str,
            now: OffsetDateTime,
        ) -> Later<'a, Outcome, gate::Error> {
            Box::pin(gate::propose(
                work,
                from,
                &self.0,
                key,
                self.1.as_ref(),
                now,
            ))
        }
    }

    fn pays() -> Say {
        let to = "Scan shop".to_owned();
        Say::Step(Stepped::Wants(Box::new(Wants(Pay { to }, Some(QUESTION)))))
    }

    fn notes() -> Say {
        let text = "Scans are here".to_owned();
        Say::Step(Stepped::Wants(Box::new(Wants(Note { text }, None))))
    }

    /// What the agent or the checker says next.
    enum Say {
        Step(Stepped),
        From(i32),
        Check(Verdict),
        Nothing,
        /// Everything was stopped in this moment.
        Stopped,
        /// This, but only when the test lets it go on.
        Slow(Box<Say>),
    }

    fn did(found: &str) -> Say {
        Say::Step(Stepped::Did {
            found: found.to_owned(),
            proof: vec![],
        })
    }

    fn proves(found: &str) -> Say {
        Say::Step(Stepped::Did {
            found: found.to_owned(),
            proof: vec![proof()],
        })
    }

    fn proof() -> Proof {
        Proof::Link {
            label: "Test report".to_owned(),
            url: "https://example.com/report".to_owned(),
        }
    }

    fn cannot(why: &str) -> Say {
        Say::Step(Stepped::Cannot {
            why: why.to_owned(),
        })
    }

    fn bad(why: &str) -> Say {
        Say::Check(Verdict::NotGood {
            why: why.to_owned(),
        })
    }

    const GOOD: Say = Say::Check(Verdict::Good);

    /// Says what the script says, and remembers what it was asked.
    #[derive(Default)]
    struct Script {
        says: Mutex<VecDeque<Say>>,
        asked: Mutex<Vec<String>>,
        thinking: Notify,
        go_on: Notify,
    }

    impl Script {
        async fn next(&self, asked: String) -> Result<Say, NoAnswer> {
            self.asked.lock().unwrap().push(asked);
            let say = self.says.lock().unwrap().pop_front();
            match say.expect("nobody should have asked") {
                Say::Nothing => Err(NoAnswer::Silent),
                Say::Stopped => Err(NoAnswer::Gate(gate::Error::Stopped)),
                Say::Slow(say) => {
                    self.thinking.notify_one();
                    self.go_on.notified().await;
                    match *say {
                        Say::Nothing => Err(NoAnswer::Silent),
                        say => Ok(say),
                    }
                }
                say => Ok(say),
            }
        }
    }

    impl Thinks for Script {
        fn step<'a>(
            &'a self,
            task: &'a Task,
            position: i32,
            ended: &'a [End],
        ) -> Later<'a, Stepped, NoAnswer> {
            Box::pin(async move {
                let after = match ended {
                    [] => String::new(),
                    [end] => format!(" after {end:?}"),
                    ends => format!(" after {ends:?}"),
                };
                let asked = format!("step {position} of try {}{after}", task.round);
                match self.next(asked).await? {
                    Say::Step(step) => Ok(step),
                    _ => panic!("the script has no step here"),
                }
            })
        }

        fn again<'a>(&'a self, task: &'a Task) -> Later<'a, i32, NoAnswer> {
            Box::pin(async move {
                let remark = task.remark.as_deref().unwrap_or_default();
                match self.next(format!("again: {remark}")).await? {
                    Say::From(position) => Ok(position),
                    _ => panic!("the script has no such answer here"),
                }
            })
        }

        fn check<'a>(
            &'a self,
            task: &'a Task,
            ended: &'a [(i32, End)],
        ) -> Later<'a, Verdict, NoAnswer> {
            Box::pin(async move {
                let ended = if ended.is_empty() {
                    String::new()
                } else {
                    format!(" {ended:?}")
                };
                match self
                    .next(format!("check try {}{ended}", task.round))
                    .await?
                {
                    Say::Check(verdict) => Ok(verdict),
                    _ => panic!("the script has no verdict here"),
                }
            })
        }
    }

    struct Moved(Mutex<OffsetDateTime>);

    impl Clock for Moved {
        fn now(&self) -> OffsetDateTime {
            *self.0.lock().unwrap()
        }
    }

    struct Staff;

    impl Permissions for Staff {
        fn of<'a>(
            &'a self,
            work: &'a mut Work,
            agent: AgentId,
        ) -> Later<'a, Option<Permission>, gate::Error> {
            Box::pin(async move { Ok(records::agent(work, agent).await?.map(|a| a.permission)) })
        }
    }

    struct World {
        database: TestDatabase,
        workspace: WorkspaceId,
        clock: Arc<Moved>,
        script: Arc<Script>,
        payments: Arc<Fake<Pay>>,
        notes: Arc<Fake<Note>>,
        swaps: Arc<Fake<Swap>>,
        owner: MemberId,
        business: BusinessId,
        team: TeamId,
        checkers: TeamId,
        erik: AgentId,
        maya: AgentId,
        task: TaskId,
    }

    async fn add_agent(
        work: &mut Work,
        name: &str,
        team: TeamId,
        checker: Option<AgentId>,
    ) -> AgentId {
        let new = NewAgent {
            team,
            name,
            role: "Developer",
            permission: Permission::Act,
            reports_to: None,
            checker,
            monthly_limit: eur(5_000),
        };
        records::add_agent(work, new, NOW).await.unwrap()
    }

    const fn new_task(agent: AgentId) -> NewTask<'static> {
        NewTask {
            agent,
            business: None,
            kind: "fixing",
            title: "Fix the PDF import",
            why: "Three customers reported it.",
            steps: &[
                NewStep {
                    text: "Reproduce it",
                    who: "Erik",
                },
                NewStep {
                    text: "Run all tests",
                    who: "Erik",
                },
            ],
        }
    }

    impl World {
        async fn new(says: impl IntoIterator<Item = Say>) -> Self {
            let database = TestDatabase::new().await;
            let store = database.store();
            let workspace = store.create_workspace("One").await.unwrap();
            let mut work = store.begin(workspace).await.unwrap();
            let owner = Uuid::now_v7();
            sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
                .bind(owner)
                .bind("owner@example.com")
                .execute(work.connection())
                .await
                .unwrap();
            let business = NewBusiness {
                industry: None,
                name: "Invoice check",
                stage: Stage::Selling,
                running: Running::Fully,
                health: None,
            };
            let business = records::add_business(&mut work, business).await.unwrap();
            let mut teams = Vec::new();
            for (name, business) in [("Product", Some(business)), ("Headquarters", None)] {
                let team = NewTeam {
                    business,
                    name,
                    note: None,
                    health: None,
                    budget: eur(0),
                };
                teams.push(records::add_team(&mut work, team).await.unwrap());
            }
            let [team, checkers] = teams[..] else {
                panic!("two teams")
            };
            let maya = add_agent(&mut work, "Maya", checkers, None).await;
            let erik = add_agent(&mut work, "Erik", team, Some(maya)).await;
            let task = run::start(&mut work, new_task(erik), NOW).await.unwrap();
            work.commit().await.unwrap();
            let script = Script {
                says: Mutex::new(says.into_iter().collect()),
                ..Script::default()
            };
            Self {
                workspace,
                clock: Arc::new(Moved(Mutex::new(NOW))),
                script: Arc::new(script),
                payments: Arc::default(),
                notes: Arc::default(),
                swaps: Arc::default(),
                owner: owner.into(),
                business,
                team,
                checkers,
                erik,
                maya,
                task,
                database,
            }
        }

        async fn work(&self) -> Work {
            self.database.store().begin(self.workspace).await.unwrap()
        }

        /// A new one each time, as if the last one was killed.
        fn runner(&self) -> Runner {
            Runner {
                store: self.database.store().clone(),
                workspace: self.workspace,
                clock: self.clock.clone(),
                mind: self.script.clone(),
            }
        }

        fn worker(&self) -> Worker {
            Worker {
                store: self.database.store().clone(),
                workspace: self.workspace,
                clock: self.clock.clone(),
                services: Services::default()
                    .does::<Pay, _>(&self.payments)
                    .does::<Note, _>(&self.notes)
                    .does_and_reverses::<Swap, _>(&self.swaps),
                permissions: Arc::new(Staff),
            }
        }

        /// Does the one job that is due, if there is one.
        async fn turn(&self) -> Option<Result<(), run::Error>> {
            let store = self.database.store();
            let job = jobs::take(store, self.workspace, self.clock.now())
                .await
                .unwrap()?;
            if job.kind == run::TASK {
                return Some(self.runner().deliver(&job).await);
            }
            self.worker().deliver(&job).await.unwrap();
            Some(Ok(()))
        }

        /// Does everything that is due now.
        async fn turns(&self) {
            for _ in 0..50 {
                match self.turn().await {
                    None => return,
                    Some(done) => done.unwrap(),
                }
            }
            panic!("it never ends");
        }

        async fn after(&self, time: Duration) {
            *self.clock.0.lock().unwrap() += time;
            self.turns().await;
        }

        fn say(&self, says: impl IntoIterator<Item = Say>) {
            self.script.says.lock().unwrap().extend(says);
        }

        /// What the agent and the checker were asked since the last look.
        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut self.script.asked.lock().unwrap())
        }

        async fn task(&self) -> Task {
            let mut work = self.work().await;
            tasks::task(&mut work, self.task).await.unwrap().unwrap()
        }

        async fn found(&self) -> Vec<Option<String>> {
            let steps = self.task().await.steps;
            steps.into_iter().map(|step| step.found).collect()
        }

        async fn questions(&self) -> Vec<QuestionId> {
            let mut work = self.work().await;
            let ids: Vec<Uuid> = sqlx::query_scalar("select id from app.questions order by id")
                .fetch_all(work.connection())
                .await
                .unwrap();
            ids.into_iter().map(QuestionId::from).collect()
        }

        async fn answer(&self, answer: Answer) {
            let question = *self.questions().await.last().unwrap();
            let mut work = self.work().await;
            gate::answer(&mut work, question, self.owner, answer, self.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn undo(&self) {
            let question = *self.questions().await.last().unwrap();
            let mut work = self.work().await;
            gate::undo(&mut work, question, self.owner, self.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn stop(&self) {
            let mut work = self.work().await;
            let now = self.clock.now();
            gate::stop_all(&mut work, self.owner, now).await.unwrap();
            work.commit().await.unwrap();
            let mut work = self.work().await;
            gate::refuse_approved(&mut work, now).await.unwrap();
            work.commit().await.unwrap();
        }

        async fn start(&self, team: TeamId) {
            let mut work = self.work().await;
            let stop = gate::last_stop(&mut work).await.unwrap().unwrap();
            let teams = [self.team, self.checkers];
            let now = self.clock.now();
            gate::start_team(&mut work, team, &teams, stop.at, self.owner, now)
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn write(&self, statement: &'static str, id: Uuid) {
            let mut work = self.work().await;
            sqlx::query(statement)
                .bind(id)
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn busy(&self) -> Vec<AgentId> {
            tasks::busy(&mut self.work().await).await.unwrap()
        }
    }

    fn some(words: &[&str]) -> Vec<Option<String>> {
        words.iter().map(|word| Some((*word).to_owned())).collect()
    }

    #[tokio::test]
    async fn each_step_is_saved_and_another_worker_goes_on_at_the_next() {
        let world = World::new([did("It fails"), proves("All pass"), GOOD]).await;
        world.turn().await.unwrap().unwrap();
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        assert_eq!(world.found().await, [Some("It fails".to_owned()), None]);
        world.turn().await.unwrap().unwrap();
        assert_eq!(world.asked(), ["step 2 of try 1"]);
        assert_eq!(world.found().await, some(&["It fails", "All pass"]));
        // The work is there, and nobody looked at it yet.
        assert_eq!(world.task().await.state, State::Running);
        world.turn().await.unwrap().unwrap();
        assert_eq!(world.asked(), ["check try 1"]);
        let task = world.task().await;
        assert_eq!((task.state, task.at_work), (State::Done, None));
        assert_eq!(task.proof, [proof()]);
        world.after(Duration::days(30)).await;
        assert_eq!(world.asked(), Vec::<String>::new());
    }

    /// The worker is gone in the middle of a step. Nothing of the step was saved, so it is thought
    /// about again, once the lease is over.
    #[tokio::test]
    async fn a_worker_that_is_killed_is_followed_by_another() {
        let world = World::new([Say::Slow(Box::new(did("Never said")))]).await;
        tokio::select! {
            _ = world.turn() => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        assert_eq!(world.busy().await, [world.erik]);
        world.after(jobs::LEASE - SECOND).await;
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        world.say([did("It fails"), proves("All pass"), GOOD]);
        world.after(SECOND).await;
        assert_eq!(
            world.asked(),
            ["step 1 of try 1", "step 2 of try 1", "check try 1"]
        );
        assert_eq!(world.found().await, some(&["It fails", "All pass"]));
    }

    /// It was only slow. What it says when somebody else has gone on is dropped.
    #[tokio::test]
    async fn a_step_is_saved_once_when_two_workers_have_it() {
        for late in [did("Late"), cannot("Late"), pays()] {
            let world = World::new([Say::Slow(Box::new(late))]).await;
            let slow = world.turn();
            tokio::pin!(slow);
            tokio::select! {
                _ = &mut slow => panic!("it was to hang"),
                () = world.script.thinking.notified() => {}
            }
            *world.clock.0.lock().unwrap() += jobs::LEASE;
            world.say([did("First")]);
            world.turn().await.unwrap().unwrap();
            world.script.go_on.notify_one();
            slow.await.unwrap().unwrap();
            let task = world.task().await;
            assert_eq!(task.state, State::Running);
            assert_eq!(world.found().await, [Some("First".to_owned()), None]);
            assert_eq!(world.questions().await, []);
        }
    }

    /// The step it is slow with was asked about again since, after the owner said no.
    #[tokio::test]
    async fn a_late_answer_is_dropped_also_when_the_step_is_the_same() {
        let world = World::new([Say::Slow(Box::new(did("Late")))]).await;
        let slow = world.turn();
        tokio::pin!(slow);
        tokio::select! {
            _ = &mut slow => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        *world.clock.0.lock().unwrap() += jobs::LEASE;
        world.say([pays()]);
        world.turn().await.unwrap().unwrap();
        world.answer(Answer::No).await;
        *world.clock.0.lock().unwrap() += FINAL;
        world.say([Say::Slow(Box::new(did("Without scans")))]);
        let next = world.turn();
        tokio::pin!(next);
        tokio::select! {
            _ = &mut next => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        world.script.go_on.notify_one();
        slow.await.unwrap().unwrap();
        assert_eq!(world.found().await, [None, None]);
        assert_eq!(world.busy().await, [world.erik]);
        world.script.go_on.notify_one();
        next.await.unwrap().unwrap();
        assert_eq!(
            world.found().await,
            [Some("Without scans".to_owned()), None]
        );
    }

    /// The job was given to another worker before this one began.
    #[tokio::test]
    async fn a_worker_that_lost_its_job_does_not_begin() {
        let world = World::new([Say::Slow(Box::new(did("It fails")))]).await;
        let store = world.database.store();
        let lost = jobs::take(store, world.workspace, NOW).await.unwrap();
        *world.clock.0.lock().unwrap() += jobs::LEASE;
        let has_it = world.turn();
        tokio::pin!(has_it);
        tokio::select! {
            _ = &mut has_it => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        world.runner().deliver(&lost.unwrap()).await.unwrap();
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        world.script.go_on.notify_one();
        has_it.await.unwrap().unwrap();
        assert_eq!(world.found().await, [Some("It fails".to_owned()), None]);
    }

    /// A new try needs new proof, and what the owner reads says that.
    #[tokio::test]
    async fn the_proof_of_an_earlier_try_does_not_count() {
        let world = World::new([proves("It fails"), cannot("The tests do not start.")]).await;
        world.turns().await;
        let mut work = world.work().await;
        run::try_again(&mut work, world.task, 1, NOW).await.unwrap();
        work.commit().await.unwrap();
        world.say([did("All pass")]);
        world.turns().await;
        let task = world.task().await;
        assert_eq!(task.state, State::Failed);
        assert_eq!(
            task.remark.as_deref(),
            Some("This try gave no proof that the work was done.")
        );
    }

    /// Whoever comes too late, and with nothing, leaves the job with the one who has it now.
    #[tokio::test]
    async fn a_worker_that_gives_up_late_takes_nothing_from_the_next_one() {
        let slow = |say| Say::Slow(Box::new(say));
        let world = World::new([slow(Say::Nothing), slow(did("It fails"))]).await;
        let first = world.turn();
        tokio::pin!(first);
        tokio::select! {
            _ = &mut first => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        *world.clock.0.lock().unwrap() += jobs::LEASE;
        let second = world.turn();
        tokio::pin!(second);
        tokio::select! {
            _ = &mut second => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        world.script.go_on.notify_one();
        first.await.unwrap().unwrap_err();
        assert_eq!(world.busy().await, [world.erik]);
        *world.clock.0.lock().unwrap() += TEN / 2;
        assert!(world.turn().await.is_none(), "it is still being done");
        world.script.go_on.notify_one();
        second.await.unwrap().unwrap();
        assert_eq!(world.found().await, [Some("It fails".to_owned()), None]);
    }

    /// Always has an answer at once.
    struct Quick;

    impl Thinks for Quick {
        fn step<'a>(
            &'a self,
            _: &'a Task,
            _: i32,
            ended: &'a [End],
        ) -> Later<'a, Stepped, NoAnswer> {
            Box::pin(async move {
                let say = if ended.is_empty() {
                    notes()
                } else {
                    proves("All pass")
                };
                match say {
                    Say::Step(step) => Ok(step),
                    _ => Err(NoAnswer::Silent),
                }
            })
        }

        fn again<'a>(&'a self, _: &'a Task) -> Later<'a, i32, NoAnswer> {
            Box::pin(async { Ok(1) })
        }

        fn check<'a>(&'a self, _: &'a Task, _: &'a [(i32, End)]) -> Later<'a, Verdict, NoAnswer> {
            Box::pin(async { Ok(Verdict::Good) })
        }
    }

    /// Four workers and eight tasks of the same agent, and each job comes twice at the same moment.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn workers_do_not_block_each_other() {
        let world = Arc::new(World::new([]).await);
        let mut ids = vec![world.task];
        let mut work = world.work().await;
        for _ in 1..8 {
            ids.push(
                run::start(&mut work, new_task(world.erik), NOW)
                    .await
                    .unwrap(),
            );
        }
        work.commit().await.unwrap();
        let workers = (0..4).map(|_| {
            let world = Arc::clone(&world);
            tokio::spawn(async move {
                let store = world.database.store();
                let runner = Runner {
                    mind: Arc::new(Quick),
                    ..world.runner()
                };
                for _ in 0..200 {
                    let now = world.clock.now();
                    let Some(job) = jobs::take(store, world.workspace, now).await.unwrap() else {
                        *world.clock.0.lock().unwrap() += SECOND;
                        continue;
                    };
                    if job.kind == run::TASK {
                        let (one, two) = tokio::join!(runner.deliver(&job), runner.deliver(&job));
                        one.unwrap();
                        two.unwrap();
                    } else {
                        world.worker().deliver(&job).await.unwrap();
                    }
                }
            })
        });
        let all = all_of(workers.collect());
        let wait = std::time::Duration::from_secs(40);
        tokio::time::timeout(wait, all).await.unwrap();
        let mut work = world.work().await;
        for id in ids {
            let task = tasks::task(&mut work, id).await.unwrap().unwrap();
            assert_eq!(task.state, State::Done);
            assert_eq!(task.proof.len(), 2, "each step was saved once");
        }
        assert_eq!(world.notes.calls().len(), 16);
    }

    async fn all_of(workers: Vec<tokio::task::JoinHandle<()>>) {
        for worker in workers {
            worker.await.unwrap();
        }
    }

    #[tokio::test]
    async fn a_step_that_acts_waits_for_the_owner() {
        let world = World::new([pays()]).await;
        world.turns().await;
        let task = world.task().await;
        assert_eq!((task.state, task.at_work), (State::Waiting, None));
        assert_eq!(world.questions().await.len(), 1);
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        // However long that takes, nothing is paid and nobody is asked twice.
        world.after(Duration::hours(5)).await;
        assert_eq!(world.payments.calls(), []);
        assert_eq!(world.asked(), Vec::<String>::new());

        world.answer(YES).await;
        world.after(TEN - SECOND).await;
        assert_eq!(world.payments.calls(), []);
        assert_eq!(world.task().await.state, State::Waiting);
        world.say([did("Scans are here"), proves("All pass"), GOOD]);
        world.after(SECOND).await;
        world.after(FINAL - TEN).await;
        assert_eq!(world.payments.calls().len(), 1);
        assert_eq!(
            world.asked(),
            [
                "step 1 of try 1 after Done",
                "step 2 of try 1",
                "check try 1 [(1, Done)]"
            ]
        );
        assert_eq!(world.task().await.state, State::Done);
        assert_eq!(world.questions().await.len(), 1);
    }

    /// The owner can undo a no for ten minutes too, so the agent does not hear of it before.
    #[tokio::test]
    async fn a_no_is_heard_when_it_can_no_longer_be_undone() {
        let world = World::new([pays()]).await;
        world.turns().await;
        world.answer(Answer::No).await;
        world.after(TEN - SECOND).await;
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        world.say([cannot("There are no scans to test with.")]);
        world.after(FINAL - TEN).await;
        assert_eq!(world.asked(), ["step 1 of try 1 after NotDone"]);
        let task = world.task().await;
        assert_eq!(task.state, State::Failed);
        assert_eq!(
            task.remark.as_deref(),
            Some("There are no scans to test with.")
        );
        assert_eq!(world.payments.calls(), []);
    }

    /// The service did not say whether it was paid. The agent is told just that.
    #[tokio::test]
    async fn an_agent_hears_that_nobody_knows() {
        let world = World::new([pays()]).await;
        world.payments.answer(Some(Trouble::Unsure(())));
        world.turns().await;
        world.answer(YES).await;
        world.say([cannot("Ask the shop whether it was paid.")]);
        world.after(TEN).await;
        world.after(FINAL - TEN).await;
        assert_eq!(
            world.asked().last().unwrap(),
            "step 1 of try 1 after Unsure"
        );
    }

    /// A stop is no answer. When the team starts the owner is asked again, and until then the agent
    /// hears nothing.
    #[tokio::test]
    async fn r09_a_yes_that_a_stop_took_back_is_asked_again() {
        let world = World::new([pays()]).await;
        world.turns().await;
        world.answer(YES).await;
        world.stop().await;
        // The task itself is looked at while its action is still refused by the stop.
        world.after(TEN).await;
        world.after(TEN).await;
        let mut work = world.work().await;
        let action = tasks::task(&mut work, world.task).await.unwrap().unwrap();
        let action = action.steps[0].action.unwrap();
        let ended = gate::end_of(&mut work, action, world.clock.now()).await;
        assert_eq!(ended.unwrap(), None);
        drop(work);
        world.start(world.team).await;
        world.after(HALF).await;
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        assert_eq!(world.payments.calls(), []);
        assert_eq!(world.questions().await.len(), 2);
        world.answer(YES).await;
        world.say([cannot("Enough")]);
        world.after(TEN).await;
        world.after(FINAL - TEN).await;
        assert_eq!(world.payments.calls().len(), 1);
        assert_eq!(world.asked(), ["step 1 of try 1 after Done"]);
    }

    /// So that a step that is just beginning is seen by the stop.
    #[tokio::test]
    async fn r09_a_stop_waits_for_what_is_just_beginning() {
        let world = World::new([]).await;
        let mut begins = world.work().await;
        gate::may_begin(&mut begins, world.team).await.unwrap();
        let settle = world.stop();
        tokio::pin!(settle);
        let wait = std::time::Duration::from_millis(300);
        tokio::time::timeout(wait, &mut settle).await.unwrap_err();
        begins.commit().await.unwrap();
        settle.await;
        let mut late = world.work().await;
        let refused = gate::may_begin(&mut late, world.team).await;
        assert!(matches!(refused, Err(gate::Error::Stopped)));
    }

    #[tokio::test]
    async fn what_an_agent_may_do_alone_goes_through_the_gate_too() {
        let world = World::new([notes()]).await;
        world.turn().await.unwrap().unwrap();
        assert_eq!(world.notes.calls(), []);
        assert_eq!(world.task().await.state, State::Waiting);
        world.say([did("Noted"), proves("All pass"), GOOD]);
        world.after(HALF).await;
        assert_eq!(world.notes.calls().len(), 1);
        assert_eq!(world.questions().await, []);
        assert_eq!(world.task().await.state, State::Done);
    }

    #[tokio::test]
    async fn a_step_asks_three_times_at_most() {
        let world = World::new([pays()]).await;
        world.turns().await;
        for asked in 1..=3 {
            assert_eq!(world.questions().await.len(), asked);
            world.answer(Answer::No).await;
            world.say([pays()]);
            world.after(FINAL).await;
        }
        assert_eq!(world.questions().await.len(), 3);
        let task = world.task().await;
        assert_eq!(task.state, State::Failed);
        assert_eq!(
            task.remark.as_deref(),
            Some("One step asked three times for something that was not done.")
        );
    }

    #[tokio::test]
    async fn r09_after_a_stop_no_step_begins() {
        let world = World::new([did("It fails")]).await;
        world.turn().await.unwrap().unwrap();
        world.stop().await;
        world.after(Duration::hours(5)).await;
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        // Only the team of the agent. The checker still stands still.
        world.start(world.team).await;
        world.say([proves("All pass")]);
        world.after(HALF).await;
        assert_eq!(world.asked(), ["step 2 of try 1"]);
        world.after(Duration::hours(5)).await;
        assert_eq!(world.asked(), Vec::<String>::new());
        world.start(world.checkers).await;
        world.say([GOOD]);
        world.after(HALF).await;
        assert_eq!(world.asked(), ["check try 1"]);
        assert_eq!(world.task().await.state, State::Done);
    }

    /// What was begun is finished. What it wanted to do is not proposed, but thought about again when
    /// the team starts.
    #[tokio::test]
    async fn r09_a_stop_in_the_middle_of_a_step() {
        for (say, found, asked) in [
            (
                did("It fails"),
                Some("It fails".to_owned()),
                "step 2 of try 1",
            ),
            (pays(), None, "step 1 of try 1"),
            (notes(), None, "step 1 of try 1"),
        ] {
            let world = World::new([Say::Slow(Box::new(say))]).await;
            {
                let step = world.turn();
                tokio::pin!(step);
                tokio::select! {
                    _ = &mut step => panic!("it was to hang"),
                    () = world.script.thinking.notified() => {}
                }
                world.stop().await;
                assert_eq!(world.busy().await, [world.erik]);
                world.script.go_on.notify_one();
                step.await.unwrap().unwrap();
            }
            assert_eq!(world.busy().await, []);
            world.after(Duration::hours(5)).await;
            assert_eq!(world.asked(), ["step 1 of try 1"]);
            assert_eq!(world.found().await, [found, None]);
            assert_eq!(world.questions().await, []);
            assert_eq!(world.notes.calls(), []);
            world.start(world.team).await;
            world.say([Say::Nothing]);
            *world.clock.0.lock().unwrap() += HALF;
            world.turn().await.unwrap().unwrap_err();
            assert_eq!(world.asked(), [asked]);
        }
    }

    /// Whoever worked on it when the machine went away does not look busy for ever after a stop.
    #[tokio::test]
    async fn r09_nobody_is_busy_who_is_gone() {
        let world = World::new([Say::Slow(Box::new(did("Never said")))]).await;
        tokio::select! {
            _ = world.turn() => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        world.stop().await;
        assert_eq!(world.busy().await, [world.erik]);
        world.after(jobs::LEASE).await;
        assert_eq!(world.busy().await, []);
    }

    #[tokio::test]
    async fn nothing_begins_while_the_agent_or_its_business_is_paused() {
        let world = World::new([]).await;
        let (erik, maya, business) = (
            Uuid::from(world.erik),
            Uuid::from(world.maya),
            Uuid::from(world.business),
        );
        let pause = "update app.agents set state = 'paused', paused_at = now() where id = $1";
        let on = "update app.agents set state = 'waiting', paused_at = null where id = $1";
        world.write(pause, erik).await;
        world.after(Duration::hours(1)).await;
        assert_eq!(world.asked(), Vec::<String>::new());
        world.write(on, erik).await;
        let pause_business = "update app.businesses set paused_at = now() where id = $1";
        world.write(pause_business, business).await;
        world.after(Duration::hours(1)).await;
        assert_eq!(world.asked(), Vec::<String>::new());
        let go = "update app.businesses set paused_at = null where id = $1";
        world.write(go, business).await;
        // A checker that is paused holds up the check and not the work.
        world.write(pause, maya).await;
        world.say([did("It fails"), proves("All pass")]);
        world.after(HALF).await;
        assert_eq!(world.asked(), ["step 1 of try 1", "step 2 of try 1"]);
        world.write(on, maya).await;
        // Nobody checks the work of an agent that is paused.
        world.write(pause, erik).await;
        world.after(HALF).await;
        assert_eq!(world.asked(), Vec::<String>::new());
        world.write(on, erik).await;
        world.say([GOOD]);
        world.after(HALF).await;
        assert_eq!(world.asked(), ["check try 1"]);
    }

    /// The agent is of a shared team, and the work is for a business that is paused.
    #[tokio::test]
    async fn nothing_begins_for_a_business_that_is_paused() {
        let world = World::new([]).await;
        let mut work = world.work().await;
        let ada = add_agent(&mut work, "Ada", world.checkers, Some(world.maya)).await;
        let new = NewTask {
            business: Some(world.business),
            ..new_task(ada)
        };
        run::start(&mut work, new, NOW).await.unwrap();
        work.commit().await.unwrap();
        let pause = "update app.businesses set paused_at = now() where id = $1";
        world.write(pause, world.business.into()).await;
        world.after(Duration::hours(1)).await;
        assert_eq!(world.asked(), Vec::<String>::new());
    }

    #[tokio::test]
    async fn the_checker_sends_it_back_and_it_is_done_again() {
        let world = World::new([
            did("It fails"),
            proves("All pass"),
            bad("Two tests are missing."),
            Say::From(2),
            proves("Now all"),
            GOOD,
        ])
        .await;
        world.turns().await;
        assert_eq!(
            world.asked(),
            [
                "step 1 of try 1",
                "step 2 of try 1",
                "check try 1",
                "again: Two tests are missing.",
                "step 2 of try 2",
                "check try 2",
            ]
        );
        let task = world.task().await;
        assert_eq!((task.state, task.round), (State::Done, 2));
        assert_eq!(world.found().await, some(&["It fails", "Now all"]));
    }

    /// A step that does not exist is no answer. Everything is done again then.
    #[tokio::test]
    async fn an_agent_that_does_not_know_where_to_start_starts_over() {
        for from in [0, 3, -1] {
            let world = World::new([
                did("It fails"),
                proves("All pass"),
                bad("Two tests are missing."),
                Say::From(from),
                Say::Nothing,
            ])
            .await;
            while world.turn().await.unwrap().is_ok() {}
            assert_eq!(world.asked().last().unwrap(), "step 1 of try 2", "{from}");
            assert_eq!(world.found().await, [None, None]);
        }
    }

    #[tokio::test]
    async fn after_three_times_the_owner_sees_what_the_checker_misses() {
        let mut says = vec![did("It fails")];
        for time in 1..=3 {
            says.extend([proves("All pass"), bad(&format!("Not good {time}."))]);
            if time < 3 {
                says.push(Say::From(2));
            }
        }
        let world = World::new(says).await;
        world.turns().await;
        let task = world.task().await;
        assert_eq!((task.state, task.round), (State::Failed, 3));
        assert_eq!(task.remark.as_deref(), Some("Not good 3."));

        // The owner lets Erik try again. All steps were done, so it starts over.
        world.asked();
        let mut work = world.work().await;
        run::try_again(&mut work, world.task, 3, world.clock.now())
            .await
            .unwrap();
        work.commit().await.unwrap();
        world.say([did("It fails"), proves("Really all"), GOOD]);
        world.turns().await;
        assert_eq!(
            world.asked(),
            ["step 1 of try 4", "step 2 of try 4", "check try 4"]
        );
        assert_eq!(world.task().await.state, State::Done);
    }

    #[tokio::test]
    async fn r15_work_without_proof_is_not_even_checked() {
        let world = World::new([did("It fails"), did("All pass, believe me")]).await;
        world.turns().await;
        assert_eq!(world.asked(), ["step 1 of try 1", "step 2 of try 1"]);
        let task = world.task().await;
        assert_eq!(task.state, State::Failed);
        assert_eq!(
            task.remark.as_deref(),
            Some("This try gave no proof that the work was done.")
        );
    }

    /// What a model says is not trusted. Half of an answer is not saved either.
    #[tokio::test]
    async fn an_answer_that_cannot_be_used_ends_the_task() {
        let no_words = Proof::Picture {
            alt_text: String::new(),
            url: "https://example.com/a.png".to_owned(),
        };
        let pay = Pay {
            to: "Scan shop".to_owned(),
        };
        let empty = NewQuestion {
            why: " ",
            ..QUESTION
        };
        for say in [
            did(" "),
            did("a\0b"),
            cannot(""),
            Say::Step(Stepped::Did {
                found: "All pass".to_owned(),
                proof: vec![proof(), no_words],
            }),
            Say::Step(Stepped::Wants(Box::new(Wants(pay.clone(), None)))),
            Say::Step(Stepped::Wants(Box::new(Wants(pay, Some(empty))))),
        ] {
            let world = World::new([say]).await;
            world.turns().await;
            let task = world.task().await;
            assert_eq!((task.state, task.at_work), (State::Failed, None));
            assert_eq!(
                task.remark.as_deref(),
                Some("The agent gave an answer that cannot be used.")
            );
            assert_eq!(world.found().await, [None, None]);
            assert_eq!(task.proof, []);
            assert_eq!(world.questions().await, []);
        }
    }

    /// A person has to read all of it, and nobody has read a number before it was there (R-17).
    #[tokio::test]
    async fn an_answer_has_a_size_and_no_number_from_the_future() {
        const MOST: usize = 20_000;
        let number = |size: usize, fetched_at| Proof::Number {
            value: "2".to_owned(),
            label: "Tests".to_owned(),
            source: "a".repeat(size),
            fetched_at,
        };
        let link = |size: usize| Proof::Link {
            label: "a".repeat(size),
            url: "https://example.com/report".to_owned(),
        };
        let picture = |size: usize| Proof::Picture {
            alt_text: "a".repeat(size),
            url: "https://example.com/a.png".to_owned(),
        };
        let far = |size: usize| Proof::Link {
            label: "Report".to_owned(),
            url: format!("https://{}", "a".repeat(size - 8)),
        };
        let with = |proof: Vec<Proof>| {
            Say::Step(Stepped::Did {
                found: "It fails".to_owned(),
                proof,
            })
        };
        for (say, fits) in [
            (did(&"a".repeat(MOST)), true),
            (did(&"a".repeat(MOST + 1)), false),
            (with(vec![number(MOST, NOW)]), true),
            (with(vec![number(MOST + 1, NOW)]), false),
            (with(vec![number(1, NOW + SECOND)]), false),
            (with(vec![link(MOST)]), true),
            (with(vec![link(MOST + 1)]), false),
            (with(vec![picture(MOST)]), true),
            (with(vec![picture(MOST + 1)]), false),
            (with(vec![far(MOST)]), true),
            (with(vec![far(MOST + 1)]), false),
            (with(vec![proof(); 50]), true),
            (with(vec![proof(); 51]), false),
        ] {
            let world = World::new([say]).await;
            world.turn().await.unwrap().unwrap();
            let task = world.task().await;
            assert_eq!(task.state == State::Running, fits, "{:?}", task.remark);
            assert_eq!(task.steps[0].found.is_some(), fits);
        }
        for (why, fits) in [(MOST, true), (MOST + 1, false)] {
            let said = "a".repeat(why);
            let world = World::new([cannot(&said)]).await;
            world.turn().await.unwrap().unwrap();
            let remark = world.task().await.remark;
            assert_eq!(remark.as_deref() == Some(&*said), fits);

            let says = [did("a"), proves("b"), bad(&said)];
            let world = World::new(says).await;
            for _ in 0..3 {
                world.turn().await.unwrap().unwrap();
            }
            let state = world.task().await.state;
            assert_eq!(state == State::SentBack, fits, "{state:?}");
        }
    }

    #[tokio::test]
    async fn an_agent_that_does_not_answer_is_asked_again_later() {
        let world = World::new([Say::Nothing, Say::Nothing]).await;
        world.turn().await.unwrap().unwrap_err();
        assert_eq!(world.busy().await, []);
        assert!(world.turn().await.is_none());
        *world.clock.0.lock().unwrap() += Duration::seconds(2);
        world.turn().await.unwrap().unwrap_err();
        // The wait gets longer.
        *world.clock.0.lock().unwrap() += Duration::seconds(3);
        assert!(world.turn().await.is_none());
        world.say([did("It fails"), Say::Nothing]);
        *world.clock.0.lock().unwrap() += SECOND;
        world.turn().await.unwrap().unwrap();
        // And is short again after a step that worked.
        world.turn().await.unwrap().unwrap_err();
        *world.clock.0.lock().unwrap() += Duration::seconds(2);
        world.say([proves("All pass"), GOOD]);
        world.turns().await;
        assert_eq!(world.task().await.state, State::Done);
    }

    #[tokio::test]
    async fn a_failed_task_goes_on_at_the_step_that_failed() {
        let world = World::new([did("It fails"), cannot("3 of 40 still fail.")]).await;
        world.turns().await;
        assert_eq!(world.task().await.state, State::Failed);
        world.asked();
        let mut work = world.work().await;
        let now = world.clock.now();
        run::try_again(&mut work, world.task, 1, now).await.unwrap();
        // Pressed twice.
        run::try_again(&mut work, world.task, 1, now)
            .await
            .unwrap_err();
        drop(work);
        let mut work = world.work().await;
        run::try_again(&mut work, world.task, 1, now).await.unwrap();
        work.commit().await.unwrap();
        // The first wait is the short one again.
        world.say([Say::Nothing]);
        world.turn().await.unwrap().unwrap_err();
        world.asked();
        *world.clock.0.lock().unwrap() += Duration::seconds(2);
        world.say([proves("All pass"), GOOD]);
        world.turns().await;
        assert_eq!(world.asked(), ["step 2 of try 2", "check try 2"]);
        assert_eq!(world.found().await, some(&["It fails", "All pass"]));
    }

    #[tokio::test]
    async fn the_owner_can_undo_sending_back_before_the_agent_starts_again() {
        let world = World::new([did("It fails"), proves("All pass"), GOOD]).await;
        world.turns().await;
        world.asked();
        let send_back = async || {
            let mut work = world.work().await;
            run::send_back(&mut work, world.task, 1, "Also Swedish.", world.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
        };
        send_back().await;
        world.after(TEN / 60).await;
        assert_eq!(world.asked(), Vec::<String>::new());
        let mut work = world.work().await;
        tasks::change(
            &mut work,
            world.task,
            1,
            Change::TakeBack,
            world.clock.now(),
        )
        .await
        .unwrap();
        work.commit().await.unwrap();
        world.after(TEN).await;
        assert_eq!(world.asked(), Vec::<String>::new());
        assert_eq!(world.task().await.state, State::Done);

        send_back().await;
        world.say([Say::From(2), proves("Swedish too"), GOOD]);
        world.after(HALF).await;
        assert_eq!(
            world.asked(),
            ["again: Also Swedish.", "step 2 of try 2", "check try 2"]
        );
        assert_eq!(world.task().await.state, State::Done);
    }

    /// Thinking about where to start is starting (F48). So nobody who still thinks looks idle.
    #[tokio::test]
    async fn it_is_too_late_to_undo_when_the_agent_thinks_again() {
        let world = World::new([did("It fails"), proves("All pass"), GOOD]).await;
        world.turns().await;
        let mut work = world.work().await;
        run::send_back(&mut work, world.task, 1, "Also Swedish.", NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        world.say([Say::Slow(Box::new(Say::From(1)))]);
        *world.clock.0.lock().unwrap() += HALF;
        let start = world.turn();
        tokio::pin!(start);
        tokio::select! {
            _ = &mut start => panic!("it was to hang"),
            () = world.script.thinking.notified() => {}
        }
        let mut work = world.work().await;
        let late = tasks::change(&mut work, world.task, 1, Change::TakeBack, NOW).await;
        assert!(matches!(
            late,
            Err(growthos_store::Error::Database(sqlx::Error::RowNotFound))
        ));
        drop(work);
        assert_eq!(world.busy().await, [world.erik]);
        world.script.go_on.notify_one();
        start.await.unwrap().unwrap();
        let task = world.task().await;
        assert_eq!((task.state, task.round), (State::Running, 2));
        assert_eq!(world.found().await, [None, None]);
    }

    fn swaps() -> Say {
        Say::Step(Stepped::Wants(Box::new(Wants(Swap, Some(QUESTION)))))
    }

    /// Done with the first yes, undone, and that did not work. Whatever the owner says then, it is
    /// not true that nothing was done.
    #[tokio::test]
    async fn an_agent_hears_that_it_is_still_there() {
        for (trouble, second, heard) in [
            (Trouble::NotDone(()), YES, "StillThere"),
            (Trouble::NotDone(()), Answer::No, "StillThere"),
            (Trouble::Unsure(()), Answer::No, "Unsure"),
        ] {
            let world = World::new([swaps()]).await;
            world.swaps.answer_undo(Some(trouble));
            world.turns().await;
            world.answer(YES).await;
            world.turns().await;
            assert_eq!(world.swaps.calls().len(), 1);
            world.undo().await;
            world.answer(second).await;
            // The owner's last word is final, and it is still being taken back.
            let later = world.clock.now() + Duration::hours(1);
            let action = world.task().await.steps[0].action.unwrap();
            let ended = gate::end_of(&mut world.work().await, action, later).await;
            assert_eq!(ended.unwrap(), None);
            world.turns().await;
            assert_eq!(world.swaps.reversed().len(), 1);
            world.say([cannot("Enough")]);
            world.after(FINAL).await;
            assert_eq!(
                world.asked().last().unwrap(),
                &format!("step 1 of try 1 after {heard}")
            );
        }
    }

    /// Taken back, and that worked.
    #[tokio::test]
    async fn an_agent_hears_that_nothing_is_there() {
        let world = World::new([swaps()]).await;
        world.turns().await;
        world.answer(YES).await;
        world.turns().await;
        world.undo().await;
        world.turns().await;
        world.answer(Answer::No).await;
        world.say([cannot("Enough")]);
        world.after(FINAL).await;
        assert_eq!(
            world.asked().last().unwrap(),
            "step 1 of try 1 after NotDone"
        );
    }

    /// The owner did not answer, and what the question said happens then is what the agent hears of,
    /// once it is over.
    #[tokio::test]
    async fn an_agent_hears_what_was_done_without_an_answer() {
        for (trouble, heard) in [
            (None, "Instead"),
            (Some(Trouble::NotDone(())), "NotDone"),
            (Some(Trouble::Unsure(())), "Unsure"),
        ] {
            let note = Note {
                text: "Keep it as it is".to_owned(),
            };
            let question = NewQuestion {
                no_answer: Silence {
                    text: "a note is written.",
                    then: Some(gate::Prepared::new(&note).unwrap()),
                },
                ..QUESTION
            };
            let pay = Pay {
                to: "Scan shop".to_owned(),
            };
            let wish = Stepped::Wants(Box::new(Wants(pay, Some(question))));
            let world = World::new([Say::Step(wish)]).await;
            world.turns().await;
            world.notes.answer(trouble);
            *world.clock.0.lock().unwrap() += Duration::days(2);
            let question = world.questions().await[0];
            let mut work = world.work().await;
            let now = world.clock.now();
            gate::expire(&mut work, question, Permission::Act, now)
                .await
                .unwrap();
            work.commit().await.unwrap();
            let action = world.task().await.steps[0].action.unwrap();
            let ended = gate::end_of(&mut world.work().await, action, now).await;
            assert_eq!(ended.unwrap(), None, "it is not done yet");
            world.say([cannot("Enough")]);
            world.turns().await;
            world.after(HALF).await;
            assert_eq!(world.notes.calls().len(), 1);
            assert_eq!(
                world.asked().last().unwrap(),
                &format!("step 1 of try 1 after {heard}")
            );
        }
    }

    /// It is stopped when what happens without an answer is about to be done.
    #[tokio::test]
    async fn r09_a_stop_takes_back_what_was_to_happen_without_an_answer() {
        let note = Note {
            text: "Keep it as it is".to_owned(),
        };
        let question = NewQuestion {
            no_answer: Silence {
                text: "a note is written.",
                then: Some(gate::Prepared::new(&note).unwrap()),
            },
            ..QUESTION
        };
        let pay = Pay {
            to: "Scan shop".to_owned(),
        };
        let wish = Stepped::Wants(Box::new(Wants(pay, Some(question))));
        let world = World::new([Say::Step(wish)]).await;
        world.turns().await;
        *world.clock.0.lock().unwrap() += Duration::days(2);
        let mut work = world.work().await;
        let now = world.clock.now();
        let question = world.questions().await[0];
        gate::expire(&mut work, question, Permission::Act, now)
            .await
            .unwrap();
        work.commit().await.unwrap();
        world.stop().await;
        let action = world.task().await.steps[0].action.unwrap();
        let ended = gate::end_of(&mut world.work().await, action, now).await;
        assert_eq!(ended.unwrap(), None);
    }

    /// It was done, and the task failed for another reason. The next try has to know.
    #[tokio::test]
    async fn the_next_try_knows_what_was_done() {
        let world = World::new([notes(), did(" ")]).await;
        world.turns().await;
        world.after(HALF).await;
        assert_eq!(world.task().await.state, State::Failed);
        world.asked();
        let mut work = world.work().await;
        run::try_again(&mut work, world.task, 1, world.clock.now())
            .await
            .unwrap();
        work.commit().await.unwrap();
        world.say([
            did("Noted"),
            proves("All pass"),
            bad("Not good."),
            Say::From(1),
        ]);
        world.say([did("Noted"), proves("All pass"), GOOD]);
        world.turns().await;
        assert_eq!(
            world.asked(),
            [
                "step 1 of try 2 after Done",
                "step 2 of try 2",
                "check try 2 [(1, Done)]",
                "again: Not good.",
                "step 1 of try 3 after Done",
                "step 2 of try 3",
                "check try 3 [(1, Done)]"
            ]
        );
        assert_eq!(world.notes.calls().len(), 1);
    }

    /// Somebody wanted it to be done again, so it may act once more.
    #[tokio::test]
    async fn the_next_try_may_do_it_again() {
        let world = World::new([notes(), cannot("Wrong text.")]).await;
        world.turns().await;
        world.after(HALF).await;
        let mut work = world.work().await;
        run::try_again(&mut work, world.task, 1, world.clock.now())
            .await
            .unwrap();
        work.commit().await.unwrap();
        world.say([notes(), did("Noted"), proves("All pass"), GOOD]);
        world.turns().await;
        world.after(HALF).await;
        assert_eq!(world.notes.calls().len(), 2);
        assert_eq!(world.task().await.state, State::Done);
    }

    /// A stop in the moment before a model is asked is no silence, however often it happens (R-09).
    #[tokio::test]
    async fn r09_a_stop_while_an_agent_thinks_is_no_fault_of_the_work() {
        let world = World::new([]).await;
        for _ in 0..20 {
            world.say([Say::Stopped]);
            world.turns().await;
            let task = world.task().await;
            assert_eq!((task.state, task.at_work), (State::Running, None));
            *world.clock.0.lock().unwrap() += HALF;
        }
    }

    /// The checker is only another agent, so it cannot let something happen twice.
    #[tokio::test]
    async fn only_the_owner_lets_a_step_act_again() {
        for (trouble, why) in [
            (
                None,
                "One step wanted to do more after something had already been done.",
            ),
            (
                Some(Trouble::Unsure(())),
                "Nobody knows whether something was done, and the agent wanted to do it again.",
            ),
        ] {
            let world = World::new([notes()]).await;
            world.notes.answer(trouble);
            world.say([did("Noted"), proves("All pass"), bad("Not good.")]);
            world.say([Say::From(1), notes()]);
            world.turns().await;
            world.after(HALF).await;
            assert_eq!(world.task().await.remark.as_deref(), Some(why));
            assert_eq!(world.notes.calls().len(), 1);

            let mut work = world.work().await;
            run::try_again(&mut work, world.task, 2, world.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
            world.say([notes(), did("Noted"), proves("All pass"), GOOD]);
            world.turns().await;
            world.after(HALF).await;
            assert_eq!(world.notes.calls().len(), 2);
            assert_eq!(world.task().await.state, State::Done);
        }
    }

    /// A payment was made, and the owner says no to a second one. The first is not forgotten.
    #[tokio::test]
    async fn a_no_does_not_hide_what_was_done_before() {
        let world = World::new([pays()]).await;
        world.turns().await;
        world.answer(YES).await;
        world.say([cannot("Wrong scans.")]);
        world.after(TEN).await;
        world.after(FINAL - TEN).await;
        for round in 1..=2 {
            let mut work = world.work().await;
            run::try_again(&mut work, world.task, round, world.clock.now())
                .await
                .unwrap();
            work.commit().await.unwrap();
            world.say([pays()]);
            world.turns().await;
            world.answer(Answer::No).await;
            world.say([cannot("Wrong scans.")]);
            world.after(FINAL).await;
            assert_eq!(
                world.asked().last().unwrap(),
                &format!("step 1 of try {} after [Done, NotDone]", round + 1)
            );
        }
        assert_eq!(world.payments.calls().len(), 1);
    }

    /// Nor does it happen twice when nobody knows whether it happened.
    #[tokio::test]
    async fn a_step_does_one_thing_in_a_try() {
        for (trouble, why) in [
            (
                None,
                "One step wanted to do more after something had already been done.",
            ),
            (
                Some(Trouble::Unsure(())),
                "Nobody knows whether something was done, and the agent wanted to do it again.",
            ),
        ] {
            let world = World::new([notes(), notes()]).await;
            world.notes.answer(trouble);
            world.turns().await;
            world.after(HALF).await;
            assert_eq!(world.notes.calls().len(), 1);
            let task = world.task().await;
            assert_eq!(
                (task.state, task.remark.as_deref()),
                (State::Failed, Some(why))
            );
        }
    }

    /// The owner pressed "Undo" in the last second, and that is not saved yet.
    #[tokio::test]
    async fn an_undo_that_is_on_its_way_is_waited_for() {
        let world = World::new([pays()]).await;
        world.turns().await;
        world.answer(Answer::No).await;
        *world.clock.0.lock().unwrap() += TEN - SECOND;
        let question = world.questions().await[0];
        let mut undo = world.work().await;
        gate::undo(&mut undo, question, world.owner, world.clock.now())
            .await
            .unwrap();
        world.after(HALF).await;
        undo.commit().await.unwrap();
        world.after(FINAL).await;
        assert_eq!(world.asked(), ["step 1 of try 1"]);
        assert_eq!(world.task().await.state, State::Waiting);
    }

    /// So that a pause is never saved while something begins that did not see it.
    #[tokio::test]
    async fn a_pause_waits_for_what_is_just_beginning() {
        let world = World::new([]).await;
        for (pause, id) in [
            (
                "update app.agents set state = 'paused', paused_at = now() where id = $1",
                Uuid::from(world.erik),
            ),
            (
                "update app.businesses set paused_at = now() where id = $1",
                Uuid::from(world.business),
            ),
        ] {
            let mut begins = world.work().await;
            let paused = records::is_paused(&mut begins, world.erik, None).await;
            assert!(!paused.unwrap());
            let pauses = world.write(pause, id);
            tokio::pin!(pauses);
            let wait = std::time::Duration::from_millis(300);
            tokio::time::timeout(wait, &mut pauses).await.unwrap_err();
            begins.commit().await.unwrap();
            pauses.await;
            let mut late = world.work().await;
            let paused = records::is_paused(&mut late, world.erik, None).await;
            assert!(paused.unwrap());
            drop(late);
            world
                .write(
                    "update app.agents set state = 'waiting', paused_at = null where id = $1",
                    world.erik.into(),
                )
                .await;
        }
    }

    #[tokio::test]
    async fn who_is_busy_is_whoever_thinks() {
        let slow = |say| Say::Slow(Box::new(say));
        let world = World::new([did("It fails"), slow(proves("All pass")), slow(GOOD)]).await;
        world.turn().await.unwrap().unwrap();
        for who in [world.erik, world.maya] {
            let turn = world.turn();
            tokio::pin!(turn);
            tokio::select! {
                _ = &mut turn => panic!("it was to hang"),
                () = world.script.thinking.notified() => {}
            }
            assert_eq!(world.busy().await, [who]);
            let doing = world.task().await.steps[1].state;
            let expected = if who == world.erik {
                StepState::Doing
            } else {
                StepState::Done
            };
            assert_eq!(doing, expected);
            world.script.go_on.notify_one();
            turn.await.unwrap().unwrap();
        }
        assert_eq!(world.busy().await, []);
    }

    #[tokio::test]
    async fn a_run_does_not_start_without_a_checker() {
        let world = World::new([]).await;
        let mut work = world.work().await;
        let refused = run::start(&mut work, new_task(world.maya), NOW).await;
        assert!(refused.unwrap_err().to_string().contains("checker_id"));
    }
}
