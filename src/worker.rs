//! The worker mode: does what is due.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use growthos_connect::fetch::{Fetch, NoAuthorities};
use growthos_connect::models::{self as providers, Asks, Connected, Provider};
use growthos_connect::providers::mistral::{self, Mistral};
use growthos_connect::vault::Vault;
use growthos_connect::worker::{Permissions, Services, Worker};
use growthos_connect::{Does, Trouble};
use growthos_domain::gate::Permission;
use growthos_domain::models::Models;
use growthos_domain::pages::Pages;
use growthos_domain::{AgentId, Clock, WorkspaceId};
use growthos_gate::{Approved, Error, RaiseProviderLimit, Reversal};
use growthos_runtime::asking::ANSWER;
use growthos_runtime::limit::{self, RaiseLimit};
use growthos_runtime::records;
use growthos_runtime::router::{PATIENCE, Router};
use growthos_runtime::run::{Runner, TASK};
use growthos_runtime::written::{self, StartTask};
use growthos_store::jobs::{self, Job, Which};
use growthos_store::{Store, Work};
use tokio::sync::watch;
use tracing::{error, info};

/// How long until the queue is looked at again after nothing was due.
const IDLE: Duration = Duration::from_secs(1);
/// How long after something went wrong, most likely because the database is away.
const TROUBLE: Duration = Duration::from_secs(5);

/// What an agent may do is written in its record.
struct Staff;

impl Permissions for Staff {
    fn of<'a>(
        &'a self,
        work: &'a mut Work,
        agent: AgentId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Permission>, Error>> + Send + 'a>> {
        Box::pin(async move {
            let agent = records::agent(work, agent).await?;
            Ok(agent.map(|agent| agent.permission))
        })
    }
}

/// Raises the monthly limit of an agent after the owner said yes. It is our own record, and still goes
/// through the gate.
struct Limits {
    store: Store,
    workspace: WorkspaceId,
}

/// Whether it was changed. When the database gave no clear answer, nobody knows.
fn changed(set: Result<bool, growthos_store::Error>) -> Result<(), Trouble<()>> {
    match set {
        Ok(true) => Ok(()),
        Ok(false) => Err(Trouble::NotDone(())),
        Err(_) => Err(Trouble::Unsure(())),
    }
}

impl Does<RaiseLimit> for Limits {
    type Done = ();
    type Failure = ();

    async fn run(&self, approved: Approved<RaiseLimit>) -> Result<(), Trouble<()>> {
        changed(limit::raise(&self.store, self.workspace, approved).await)
    }
}

impl Does<Reversal<RaiseLimit>> for Limits {
    type Done = ();
    type Failure = ();

    async fn run(&self, approved: Approved<Reversal<RaiseLimit>>) -> Result<(), Trouble<()>> {
        changed(limit::take_back(&self.store, self.workspace, approved).await)
    }
}

impl Limits {
    /// Saves a change of the limit of a provider, and lets the work go on that waits for it.
    async fn save(
        &self,
        change: impl AsyncFnOnce(&mut Work) -> Result<bool, growthos_store::Error>,
    ) -> Result<bool, growthos_store::Error> {
        let mut work = self.store.begin(self.workspace).await?;
        let is_changed = change(&mut work).await?;
        limit::look_again(&mut work).await?;
        work.commit().await?;
        Ok(is_changed)
    }
}

impl Does<RaiseProviderLimit> for Limits {
    type Done = ();
    type Failure = ();

    async fn run(&self, approved: Approved<RaiseProviderLimit>) -> Result<(), Trouble<()>> {
        changed(
            self.save(async |work| providers::raise_limit(work, approved).await)
                .await,
        )
    }
}

impl Does<Reversal<RaiseProviderLimit>> for Limits {
    type Done = ();
    type Failure = ();

    async fn run(
        &self,
        approved: Approved<Reversal<RaiseProviderLimit>>,
    ) -> Result<(), Trouble<()>> {
        changed(
            self.save(async |work| providers::take_limit_back(work, approved).await)
                .await,
        )
    }
}

/// Starts a task that an agent wrote, after the owner said yes.
struct Starts {
    store: Store,
    workspace: WorkspaceId,
    clock: Arc<dyn Clock>,
}

impl Does<StartTask> for Starts {
    type Done = ();
    type Failure = ();

    async fn run(&self, approved: Approved<StartTask>) -> Result<(), Trouble<()>> {
        let now = self.clock.now();
        changed(written::begin(&self.store, self.workspace, approved, now).await)
    }
}

/// Works until `stop`. What was begun by then is finished first, because an action that is cut off
/// in the middle may or may not have been done.
///
/// # Errors
///
/// This machine has no list of trusted authorities, so no page can be read.
pub async fn run(
    store: Store,
    vault: Vault,
    clock: Arc<dyn Clock>,
    stop: impl Future<Output = ()>,
) -> Result<(), NoAuthorities> {
    let pages = Fetch::new(clock.clone())?;
    let mistral: Arc<dyn Provider> = Arc::new(Mistral::new()?);
    let models = Connected {
        asks: Some(Asks {
            providers: [(mistral::NAME.to_owned(), mistral)].into(),
            vault: Arc::new(vault),
        }),
        ..models(store.clone())
    };
    let mind = (Arc::new(models) as _, Arc::new(pages) as _);
    hand_out(store, WorkspaceId::FIRST, clock, mind, stop).await;
    Ok(())
}

/// The models of the only workspace, for whoever only shows them. The worker alone asks them, and has the vault.
pub fn models(store: Store) -> Connected {
    Connected {
        store,
        workspace: WorkspaceId::FIRST,
        asks: None,
    }
}

/// The one place that hands out jobs: tasks to the run loop, questions of the owner to the router, and
/// everything else to the worker of the gate. All of it goes on side by side, because a model may think
/// for minutes and an approved action does not wait for that.
async fn hand_out(
    store: Store,
    workspace: WorkspaceId,
    clock: Arc<dyn Clock>,
    (models, pages): (Arc<dyn Models>, Arc<dyn Pages>),
    stop: impl Future<Output = ()>,
) {
    let limits = Arc::new(Limits {
        store: store.clone(),
        workspace,
    });
    let starts = Arc::new(Starts {
        store: store.clone(),
        workspace,
        clock: clock.clone(),
    });
    let worker = Worker {
        store: store.clone(),
        workspace,
        clock: clock.clone(),
        // No service is connected yet. Whatever else was approved is given up, and the inbox says so.
        services: Services::default()
            .does_and_reverses::<RaiseLimit, _>(&limits)
            .does_and_reverses::<RaiseProviderLimit, _>(&limits)
            .does::<StartTask, _>(&starts),
        permissions: Arc::new(Staff),
    };
    let router = Router {
        store: store.clone(),
        workspace,
        clock: clock.clone(),
        models,
        pages,
        patience: PATIENCE,
    };
    let router = Arc::new(router);
    let runner = Runner {
        store: store.clone(),
        workspace,
        clock: clock.clone(),
        mind: router.clone(),
    };
    let (stopping, stopped) = watch::channel(false);
    let from = (&store, workspace, &*clock);
    let gate = each(
        from,
        Which::Except(&[TASK, ANSWER]),
        stopped.clone(),
        async |job| {
            let done = worker.deliver(job).await;
            done.map_err(|problem| problem.to_string())
        },
    );
    // An agent whose model takes long does not hold up the others.
    let tasks = || {
        each(from, Which::Only(TASK), stopped.clone(), async |job| {
            let done = runner.deliver(job).await;
            done.map_err(|problem| problem.to_string())
        })
    };
    // The owner waits for an answer, so it does not stand behind the tasks.
    let answers = || {
        each(from, Which::Only(ANSWER), stopped.clone(), async |job| {
            let done = router.deliver(job).await;
            done.map_err(|problem| problem.to_string())
        })
    };
    let end = async {
        stop.await;
        let _ = stopping.send(true);
    };
    tokio::join!(end, gate, tasks(), tasks(), tasks(), answers(), answers());
}

/// Takes one job after the other and delivers it, until it is told to stop.
async fn each(
    (store, workspace, clock): (&Store, WorkspaceId, &dyn Clock),
    which: Which<'_>,
    mut stopped: watch::Receiver<bool>,
    deliver: impl AsyncFn(&Job) -> Result<(), String>,
) {
    let mut trouble = false;
    loop {
        let wait = match jobs::take_one(store, workspace, which, clock.now()).await {
            Ok(job) => {
                if trouble {
                    info!("the worker goes on");
                }
                trouble = false;
                match job {
                    None => IDLE,
                    Some(job) => {
                        // It comes back later by itself, and the others do not wait for it.
                        if let Err(problem) = deliver(&job).await {
                            error!("a job could not be done: {problem}");
                        }
                        Duration::ZERO
                    }
                }
            }
            Err(problem) => {
                error!("the worker could not do its work: {problem}");
                trouble = true;
                TROUBLE
            }
        };
        tokio::select! {
            biased;
            _ = stopped.wait_for(|stopped| *stopped) => return,
            () = tokio::time::sleep(wait) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::panic)]

    use std::pin::Pin;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use growthos_domain::models::{
        Away, Model, Models, Offer, Price, Prompt, Provider, Reply, Silence,
    };
    use growthos_domain::pages::{NotRead, Page, Pages, Visit};
    use growthos_domain::{
        AnswerId, Clock, Currency, MemberId, ModelId, Money, QuestionId, WorkspaceId,
    };
    use growthos_gate::{
        self as gate, Answer, Deadline, Decided, NewQuestion, NoAnswer, Outcome, Proposer,
        RaiseProviderLimit,
    };
    use growthos_runtime::choices::{Choice, choose};
    use growthos_runtime::records::{NewAgent, NewTeam};
    use growthos_runtime::router::ASKING;
    use growthos_runtime::tasks::{NewStep, NewTask};
    use growthos_runtime::{asking, run};
    use growthos_store::testing::TestDatabase;
    use growthos_store::{Store, Work};
    use time::OffsetDateTime;
    use time::macros::datetime;
    use tokio::sync::Notify;
    use uuid::Uuid;

    use super::{AgentId, Permission, Permissions, Staff, hand_out, records};

    /// Nobody reads a page here.
    struct NoPages;

    impl Pages for NoPages {
        fn read<'a>(
            &'a self,
            _: &'a mut Visit,
            _: &'a str,
        ) -> Pin<Box<dyn Future<Output = Result<Page, NotRead>> + Send + 'a>> {
            Box::pin(async { Err(NotRead::NoAnswer) })
        }
    }

    const NOW: OffsetDateTime = datetime!(2026-12-25 09:20 UTC);

    struct Moved(Mutex<OffsetDateTime>);

    impl Moved {
        fn pass(&self, time: time::Duration) {
            *self.0.lock().expect("a clock") += time;
        }
    }

    impl Clock for Moved {
        fn now(&self) -> OffsetDateTime {
            *self.0.lock().expect("a clock")
        }
    }

    type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

    /// Thinks for ever about whatever Erik asks, and answers Clara.
    #[derive(Default)]
    struct Slow {
        erik: Notify,
        clara: Notify,
    }

    impl Models for Slow {
        fn all(&self) -> Later<'_, Result<Vec<Offer>, Away>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn about(&self, id: ModelId) -> Later<'_, Result<Option<Model>, Away>> {
            Box::pin(async move {
                Ok(Some(Model {
                    id,
                    provider: Provider {
                        id: uuid::Uuid::nil().into(),
                        name: "Slow".to_owned(),
                        limit: None,
                        counted: Vec::new(),
                    },
                    hosted_in_eu: true,
                    allowed_for_personal_data: true,
                    price: Price {
                        input_cents: 1,
                        output_cents: 1,
                        currency: Currency::EUR,
                    },
                }))
            })
        }

        fn ask<'a>(&'a self, _: ModelId, prompt: Prompt<'a>) -> Later<'a, Result<Reply, Silence>> {
            Box::pin(async move {
                if prompt.content.contains("Erik") {
                    self.erik.notify_one();
                    std::future::pending::<()>().await;
                }
                self.clara.notify_one();
                let says = if prompt.content.contains("how_to_find_out") {
                    r#"{"title": "Stop the social ads", "why": "They brought nobody.",
                        "steps": ["Stop them"], "kind": "ad copy", "does": ["money"]}"#
                } else if prompt.content.contains("Which ads work best?") {
                    r#"{"answer": "Search ads."}"#
                } else {
                    r#"{"cannot": "No."}"#
                };
                Ok(Reply {
                    text: says.to_owned(),
                    input_tokens: 1,
                    output_tokens: 1,
                })
            })
        }
    }

    /// Adds an agent with a task and a model for it.
    async fn busy_agent(
        work: &mut Work,
        name: &str,
        limit_cents: i64,
        start: OffsetDateTime,
    ) -> AgentId {
        let eur = |cents| Money {
            cents,
            currency: Currency::EUR,
        };
        let team = NewTeam {
            business: None,
            name: "Marketing",
            note: None,
            health: None,
            budget: eur(0),
        };
        let team = records::add_team(work, team).await.expect("a team");
        let mut last = None;
        for name in ["Maya", name] {
            let agent = NewAgent {
                team,
                name,
                role: "Ads manager",
                permission: Permission::Act,
                reports_to: None,
                checker: last,
                monthly_limit: eur(limit_cents),
            };
            last = Some(
                records::add_agent(work, agent, NOW)
                    .await
                    .expect("an agent"),
            );
        }
        let agent = last.expect("an agent");
        let provider = growthos_connect::models::add_provider(work, name, true)
            .await
            .expect("a provider");
        let mut ids = Vec::new();
        for model in ["large", "small"] {
            let new = growthos_connect::models::NewModel {
                provider,
                name: model,
                kind: growthos_connect::models::Kind::Language,
                hosted_in_eu: true,
                allowed_for_personal_data: true,
                price: Price {
                    input_cents: 1,
                    output_cents: 1,
                    currency: Currency::EUR,
                },
            };
            let added = growthos_connect::models::add_model(work, new).await;
            ids.push(added.expect("a model"));
        }
        let choice = Choice {
            agent,
            kind: "ad copy",
            model: ids[0],
            backup: ids[1],
            personal_data: true,
        };
        choose(work, &Slow::default(), choice, NOW)
            .await
            .expect("a choice");
        let task = NewTask {
            agent,
            business: None,
            kind: "ad copy",
            title: "Test a new headline",
            why: "Fewer people click the old one.",
            steps: &[NewStep {
                text: "Compare both",
                who: name,
            }],
        };
        run::start(work, task, start).await.expect("a task");
        agent
    }

    /// The models of its work answer the questions of the owner too.
    async fn answers_too(work: &mut Work) {
        sqlx::query(
            "insert into app.agent_models
               (id, agent_id, task_kind, model_id, backup_model_id, personal_data, chosen_at)
             select $1, agent_id, $2, model_id, backup_model_id, personal_data, chosen_at
               from app.agent_models",
        )
        .bind(Uuid::now_v7())
        .bind(ASKING)
        .execute(work.connection())
        .await
        .expect("a model");
    }

    /// Something when nobody looks for this answer any more.
    async fn over(store: &Store, workspace: WorkspaceId, id: AnswerId) -> Option<()> {
        let mut work = store.begin(workspace).await.ok()?;
        let answer = asking::answer(&mut work, id).await.ok()??;
        (answer.state != asking::State::Looking).then_some(())
    }

    /// Looks again and again, for some seconds.
    async fn until<T>(what: &str, mut look: impl AsyncFnMut() -> Option<T>) -> T {
        for _ in 0..200 {
            if let Some(found) = look().await {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("{what} never happened")
    }

    async fn limit(store: &Store, workspace: WorkspaceId, agent: AgentId) -> i64 {
        let mut work = store.begin(workspace).await.expect("a database");
        let agent = records::agent(&mut work, agent).await.expect("an answer");
        agent.expect("an agent").monthly_limit.cents
    }

    /// The whole way of R-26: Clara asks for a higher limit, the owner says yes, and she goes on. The
    /// owner's yes is acted on while a model still thinks about something else.
    #[tokio::test]
    async fn router_the_worker_raises_a_limit_while_a_model_thinks_and_the_agent_goes_on() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.expect("a workspace");
        let mut work = store.begin(workspace).await.expect("a database");
        let owner = Uuid::now_v7();
        sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
            .bind(owner)
            .bind("owner@example.com")
            .execute(work.connection())
            .await
            .expect("an owner");
        let clara = busy_agent(&mut work, "Clara", 0, NOW).await;
        // Later, so that Clara's comes first.
        let later = NOW + time::Duration::seconds(1);
        busy_agent(&mut work, "Erik", 5_000, later).await;
        work.commit().await.expect("saved");

        let clock = Arc::new(Moved(Mutex::new(NOW)));
        let models = Arc::new(Slow::default());
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let mut working = std::pin::pin!(hand_out(
            store.clone(),
            workspace,
            clock.clone(),
            (models.clone(), Arc::new(NoPages)),
            async {
                let _ = stopped.await;
            },
        ));
        let story = async {
            let question = until("the question", async || {
                let mut work = store.begin(workspace).await.ok()?;
                sqlx::query_scalar::<_, Uuid>("select id from app.questions")
                    .fetch_optional(work.connection())
                    .await
                    .ok()?
            })
            .await;
            clock.pass(time::Duration::seconds(1));
            models.erik.notified().await;

            let mut work = store.begin(workspace).await.expect("a database");
            let (question, owner) = (QuestionId::from(question), MemberId::from(owner));
            let yes = Answer::Yes { always: false };
            gate::answer(&mut work, question, owner, yes, clock.now())
                .await
                .expect("an answer");
            work.commit().await.expect("saved");
            assert_eq!(limit(store, workspace, clara).await, 0);
            until("the higher limit", async || {
                (limit(store, workspace, clara).await == 500).then_some(())
            })
            .await;

            clock.pass(time::Duration::seconds(30));
            models.clara.notified().await;

            // The owner takes it back.
            let mut work = store.begin(workspace).await.expect("a database");
            gate::undo(&mut work, question, owner, clock.now())
                .await
                .expect("an undo");
            work.commit().await.expect("saved");
            until("the old limit", async || {
                (limit(store, workspace, clara).await == 0).then_some(())
            })
            .await;
        };
        tokio::select! {
            () = &mut working => panic!("the worker stopped"),
            () = story => {}
        }

        // Asked to stop, it still ends what it began, which Erik's model never does.
        let _ = stop.send(());
        let ended = tokio::time::timeout(Duration::from_millis(200), working).await;
        assert!(ended.is_err());
    }

    /// The same for the limit of a provider, which `connect` keeps.
    #[tokio::test]
    async fn r26_the_worker_raises_the_limit_of_a_provider_and_takes_it_back() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.expect("a workspace");
        let mut work = store.begin(workspace).await.expect("a database");
        let owner = Uuid::now_v7();
        sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
            .bind(owner)
            .bind("owner@example.com")
            .execute(work.connection())
            .await
            .expect("an owner");
        let clara = busy_agent(&mut work, "Clara", 5_000, NOW).await;
        sqlx::query("update app.providers set limit_cents = 100, limit_currency = 'EUR'")
            .execute(work.connection())
            .await
            .expect("a limit");
        let provider = sqlx::query_scalar::<_, Uuid>("select id from app.providers")
            .fetch_one(work.connection())
            .await
            .expect("a provider");
        let who = records::agent(&mut work, clara).await.expect("an answer");
        let who = who.expect("an agent");
        let from = Proposer {
            agent: who.id,
            team: who.team,
            role: who.role,
            business: who.business,
            permission: who.permission,
        };
        let limit = Money {
            cents: 100,
            currency: Currency::EUR,
        };
        let raise = RaiseProviderLimit::new(provider.into(), limit, 500);
        let decided = Decided {
            short: "Decided",
            text: "It is decided.",
        };
        let asks = NewQuestion {
            question: "Raise the monthly limit of Clara to €5?",
            recommendation: "Raise it.",
            why: "The next step could pass the limit.",
            cost: "Up to €4 more a month.",
            yes: "Raise the limit",
            no: "Keep €1",
            after_yes: decided,
            after_no: decided,
            last_time: None,
            no_answer: NoAnswer {
                text: "the limit stays.",
                then: None,
            },
            deadline: Deadline::None,
            starts_at: None,
            filter: None,
            plan: &[],
            proof: &[],
            always: None,
        };
        let asked = gate::propose(&mut work, &from, &raise, "raise", Some(&asks), NOW).await;
        let Ok(Outcome::Asked(action, question)) = asked else {
            panic!("the owner is asked")
        };
        // Clara's task waits for it, much longer than this test.
        let waits =
            "update app.tasks set state = 'waiting', limit_action_id = $1, limit_waits_until = $2";
        sqlx::query(waits)
            .bind(Uuid::from(action))
            .bind(NOW + time::Duration::days(1))
            .execute(work.connection())
            .await
            .expect("a task that waits");
        work.commit().await.expect("saved");

        let clock = Arc::new(Moved(Mutex::new(NOW)));
        let models = Arc::new(Slow::default());
        let mut working = std::pin::pin!(hand_out(
            store.clone(),
            workspace,
            clock.clone(),
            (models.clone(), Arc::new(NoPages)),
            std::future::pending(),
        ));
        let becomes = async |cents: i64| {
            until("the limit", async || {
                let mut work = store.begin(workspace).await.ok()?;
                let is = sqlx::query_scalar::<_, i64>("select limit_cents from app.providers")
                    .fetch_one(work.connection())
                    .await
                    .ok()?;
                (is == cents).then_some(())
            })
            .await;
        };
        let story = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            becomes(100).await;
            let mut work = store.begin(workspace).await.expect("a database");
            let yes = Answer::Yes { always: false };
            gate::answer(&mut work, question, owner.into(), yes, NOW)
                .await
                .expect("an answer");
            work.commit().await.expect("saved");
            becomes(500).await;
            // Her task goes on.
            clock.pass(time::Duration::minutes(1));
            let asked = tokio::time::timeout(Duration::from_secs(20), models.clara.notified());
            asked.await.expect("her model is asked");

            let mut work = store.begin(workspace).await.expect("a database");
            gate::undo(&mut work, question, owner.into(), clock.now())
                .await
                .expect("an undo");
            work.commit().await.expect("saved");
            becomes(100).await;
        };
        tokio::select! {
            () = &mut working => panic!("the worker stopped"),
            () = story => {}
        }
    }

    /// The whole way of a question: the owner asks, and an agent answers.
    #[tokio::test]
    async fn router_the_worker_finds_the_answer_to_a_question_of_the_owner() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.expect("a workspace");
        let mut work = store.begin(workspace).await.expect("a database");
        let clara = busy_agent(&mut work, "Clara", 5_000, NOW).await;
        answers_too(&mut work).await;
        let new = asking::New {
            question: "Which ads work best?",
            asked: Some(clara),
            after: None,
            about: None,
        };
        let new = asking::ask(&mut work, new, NOW).await;
        let id = new.expect("a question");
        work.commit().await.expect("saved");
        let working = std::pin::pin!(hand_out(
            store.clone(),
            workspace,
            Arc::new(Moved(Mutex::new(NOW))),
            (Arc::new(Slow::default()) as _, Arc::new(NoPages) as _),
            std::future::pending(),
        ));
        let answered = until("the answer", async || {
            let mut work = store.begin(workspace).await.ok()?;
            let answer = asking::answer(&mut work, id).await.ok()??;
            (answer.state != asking::State::Looking).then_some(answer.text)
        });
        tokio::select! {
            () = working => panic!("the worker stopped"),
            text = answered => assert_eq!(text.as_deref(), Some("Search ads.")),
        }
    }

    /// The whole way of a task from an answer (R-01): it moves money, so it starts only after the yes, and once.
    #[tokio::test]
    async fn r01_the_worker_starts_a_task_from_an_answer_only_after_the_yes() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.expect("a workspace");
        let mut work = store.begin(workspace).await.expect("a database");
        let owner = Uuid::now_v7();
        sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
            .bind(owner)
            .bind("owner@example.com")
            .execute(work.connection())
            .await
            .expect("an owner");
        let clara = busy_agent(&mut work, "Clara", 5_000, NOW).await;
        answers_too(&mut work).await;
        let new = asking::New {
            question: "Which ads work best?",
            asked: Some(clara),
            after: None,
            about: None,
        };
        let new = asking::ask(&mut work, new, NOW).await;
        let id = new.expect("a question");
        work.commit().await.expect("saved");
        let clock = Arc::new(Moved(Mutex::new(NOW)));
        let mut working = std::pin::pin!(hand_out(
            store.clone(),
            workspace,
            clock.clone(),
            (Arc::new(Slow::default()) as _, Arc::new(NoPages) as _),
            std::future::pending(),
        ));
        let tasks = async || {
            let mut work = store.begin(workspace).await.expect("a database");
            sqlx::query_scalar::<_, String>(
                "select title from app.tasks where answer_id is not null",
            )
            .fetch_all(work.connection())
            .await
            .expect("the tasks")
        };
        let story = async {
            until("the answer", async || over(store, workspace, id).await).await;
            let mut work = store.begin(workspace).await.expect("a database");
            let answer = asking::answer(&mut work, id).await.expect("a database");
            let answer = answer.expect("the answer");
            let written = asking::make_task(&mut work, &answer, NOW).await;
            let written = written.expect("a task to write");
            work.commit().await.expect("saved");
            until("the task", async || over(store, workspace, written).await).await;
            assert_eq!(tasks().await, [""; 0]);

            let mut work = store.begin(workspace).await.expect("a database");
            let question = sqlx::query_scalar::<_, Uuid>("select id from app.questions")
                .fetch_one(work.connection())
                .await
                .expect("one question");
            let yes = Answer::Yes { always: false };
            gate::answer(&mut work, question.into(), owner.into(), yes, clock.now())
                .await
                .expect("an answer");
            work.commit().await.expect("saved");
            // It can be undone until then (R-08).
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(tasks().await, [""; 0]);
            clock.pass(time::Duration::minutes(11));
            until("the start", async || {
                (!tasks().await.is_empty()).then_some(())
            })
            .await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert_eq!(tasks().await, ["Stop the social ads"]);
        };
        tokio::select! {
            () = &mut working => panic!("the worker stopped"),
            () = story => {}
        }
    }

    #[tokio::test]
    async fn the_worker_lets_an_agent_do_what_its_record_says() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.expect("a workspace");
        let mut work = store.begin(workspace).await.expect("a database");
        let nothing = Money {
            cents: 0,
            currency: Currency::EUR,
        };
        let team = NewTeam {
            business: None,
            name: "Marketing",
            note: None,
            health: None,
            budget: nothing,
        };
        let team = records::add_team(&mut work, team).await.expect("a team");
        for permission in Permission::ALL {
            let agent = NewAgent {
                team,
                name: "Clara",
                role: "Ads manager",
                permission,
                reports_to: None,
                checker: None,
                monthly_limit: nothing,
            };
            let agent = records::add_agent(&mut work, agent, OffsetDateTime::now_utc())
                .await
                .expect("an agent");
            let may = Staff.of(&mut work, agent).await.expect("an answer");
            assert_eq!(may, Some(permission));
        }
        let nobody = AgentId::from(Uuid::now_v7());
        let may = Staff.of(&mut work, nobody).await.expect("an answer");
        assert_eq!(may, None);
    }
}
