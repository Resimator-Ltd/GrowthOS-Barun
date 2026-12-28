//! The worker mode: does what is due, one thing after the other.

use std::pin::{Pin, pin};
use std::sync::Arc;
use std::time::Duration;

use growthos_connect::worker::{Permissions, Services, Worker};
use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, Clock, WorkspaceId};
use growthos_gate::Error;
use growthos_runtime::records;
use growthos_store::{Store, Work, jobs};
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

/// Works until `stop`. What was begun by then is finished first, because an action that is cut off
/// in the middle may or may not have been done.
pub async fn run(store: Store, clock: Arc<dyn Clock>, stop: impl Future<Output = ()>) {
    let worker = Worker {
        store,
        workspace: WorkspaceId::FIRST,
        clock,
        // No service is connected yet. Whatever was approved is given up, and the inbox says so.
        services: Services::default(),
        permissions: Arc::new(Staff),
    };
    let mut stop = pin!(stop);
    let mut trouble = false;
    loop {
        let wait = match jobs::take(&worker.store, worker.workspace, worker.clock.now()).await {
            Ok(job) => {
                if trouble {
                    info!("the worker goes on");
                }
                trouble = false;
                match job {
                    None => IDLE,
                    Some(job) => {
                        // It comes back later by itself, and the others do not wait for it.
                        if let Err(problem) = worker.deliver(&job).await {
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
            () = &mut stop => return,
            () = tokio::time::sleep(wait) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use growthos_domain::{Currency, Money};
    use growthos_runtime::records::{NewAgent, NewTeam};
    use growthos_store::testing::TestDatabase;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::{AgentId, Permission, Permissions, Staff, records};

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
