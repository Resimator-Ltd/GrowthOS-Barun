//! An agent that does what the browser tests tell it, and a payment service that only remembers. For
//! tests only: the program holds none of this.
//!
//! - `propose KEY` proposes a payment, through the gate like every agent.
//! - `work MINUTES` does what is due that many minutes from now, and tells what was paid.
//! - `log KEY` tells what the log says about the payment.
#![allow(clippy::print_stdout)]

use std::env;
use std::error::Error;
use std::pin::Pin;
use std::sync::Arc;

use growthos_connect::fake::Fake;
use growthos_connect::worker::{Permissions, Services, Worker};
use growthos_domain::gate::{Act, MoneyAct, Permission};
use growthos_domain::{AgentId, Clock, Currency, Money, WorkspaceId};
use growthos_gate::{
    self as gate, Action, Deadline, Decided, Filter, NewQuestion, NoAnswer, Outcome, Proposer,
};
use growthos_runtime::records::{self, NewAgent, NewTeam};
use growthos_store::{Store, Work};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

/// Nobody in the example data has this name.
const NAME: &str = "Viola";
/// The one of scripts/e2e-server.sh.
const TEST_DATABASE: &str = "growthos_e2e";
const ROLE: &str = "Buyer";
const PERMISSION: Permission = Permission::Act;

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Pay {
    to: String,
    cents: i64,
}

impl Action for Pay {
    const KIND: &'static str = "scripted_payment";
    const REVERSIBLE: bool = false;
    fn act(&self) -> Act {
        Act::Money(MoneyAct::Pay)
    }
    fn cost(&self) -> Money {
        eur(self.cents)
    }
}

const fn eur(cents: i64) -> Money {
    Money {
        cents,
        currency: Currency::EUR,
    }
}

const fn question(now: OffsetDateTime) -> NewQuestion<'static> {
    NewQuestion {
        question: "Pay the printer €80 for flyers?",
        recommendation: "Pay €80 for 500 flyers.",
        why: "The fair is on Saturday.",
        cost: "€80, once.",
        yes: "Pay €80",
        no: "Do not pay",
        after_yes: Decided {
            short: "Flyers ordered for €80",
            text: "The flyers are ordered for €80.",
        },
        after_no: Decided {
            short: "No flyers",
            text: "Nothing is paid.",
        },
        last_time: None,
        no_answer: NoAnswer {
            text: "nothing is paid.",
            then: None,
        },
        deadline: Deadline::At(now.saturating_add(Duration::hours(2))),
        starts_at: None,
        filter: Some(Filter::Money),
        plan: &[],
        proof: &[],
        always: None,
    }
}

/// So much later than now.
struct Ahead(Duration);

impl Clock for Ahead {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc() + self.0
    }
}

struct Staff;

impl Permissions for Staff {
    fn of<'a>(
        &'a self,
        work: &'a mut Work,
        agent: AgentId,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Permission>, gate::Error>> + Send + 'a>> {
        Box::pin(async move {
            let agent = records::agent(work, agent).await?;
            Ok(agent.map(|agent| agent.permission))
        })
    }
}

/// The agent, who is hired the first time.
async fn viola(work: &mut Work, now: OffsetDateTime) -> Result<Proposer, Box<dyn Error>> {
    let agents = records::agents(work).await?;
    let (agent, team) = match agents.into_iter().find(|agent| agent.name == NAME) {
        Some(viola) => (viola.id, viola.team),
        None => {
            let team = NewTeam {
                business: None,
                name: "Buying",
                note: None,
                health: None,
                budget: eur(45_000),
            };
            let team = records::add_team(work, team).await?;
            let agent = NewAgent {
                team,
                name: NAME,
                role: ROLE,
                permission: PERMISSION,
                reports_to: None,
                checker: None,
                monthly_limit: eur(5_000),
            };
            (records::add_agent(work, agent, now).await?, team)
        }
    };
    Ok(Proposer {
        agent,
        team,
        role: ROLE.to_owned(),
        business: None,
        permission: PERMISSION,
    })
}

async fn propose(store: &Store, key: &str) -> Result<(), Box<dyn Error>> {
    let now = OffsetDateTime::now_utc();
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    let viola = viola(&mut work, now).await?;
    work.commit().await?;
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    let pay = Pay {
        to: "Printer".to_owned(),
        cents: 8_000,
    };
    let said = match gate::propose(&mut work, &viola, &pay, key, Some(&question(now)), now).await {
        Ok(Outcome::Asked(..)) => "asked",
        Ok(Outcome::Approved(_)) => "approved",
        Ok(Outcome::Refused(_)) => "refused",
        Err(gate::Error::Stopped) => "stopped",
        Err(error) => return Err(error.into()),
    };
    work.commit().await?;
    println!("{said}");
    Ok(())
}

async fn work(store: Store, minutes: i64) -> Result<(), Box<dyn Error>> {
    let bank = Arc::new(Fake::<Pay>::default());
    let worker = Worker {
        store,
        workspace: WorkspaceId::FIRST,
        clock: Arc::new(Ahead(Duration::minutes(minutes))),
        services: Services::default().does::<Pay, _>(&bank),
        permissions: Arc::new(Staff),
    };
    while worker.next().await? {}
    for Pay { to, cents } in bank.calls() {
        println!("{to} {cents}");
    }
    Ok(())
}

async fn log(store: &Store, key: &str) -> Result<(), Box<dyn Error>> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    let events: Vec<String> = sqlx::query_scalar(
        "select l.event from app.audit_log l join app.actions a on a.id = l.action_id
          where a.idempotency_key = $1 order by l.id",
    )
    .bind(key)
    .fetch_all(work.connection())
    .await?;
    for event in events {
        println!("{event}");
    }
    Ok(())
}

/// Anywhere else this would give up what the owner approved there, and too early.
async fn only_in_tests(store: &Store) -> Result<(), Box<dyn Error>> {
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    let database: String = sqlx::query_scalar("select current_database()::text")
        .fetch_one(work.connection())
        .await?;
    if database == TEST_DATABASE {
        Ok(())
    } else {
        Err(format!("this is for {TEST_DATABASE} only").into())
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let store = Store::connect(&env::var("GROWTHOS_DATABASE_URL")?).await?;
    only_in_tests(&store).await?;
    let args: Vec<String> = env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["propose", key] => propose(&store, key).await,
        ["work", minutes] => work(store, minutes.parse()?).await,
        ["log", key] => log(&store, key).await,
        _ => Err("propose KEY, work MINUTES or log KEY".into()),
    }
}
