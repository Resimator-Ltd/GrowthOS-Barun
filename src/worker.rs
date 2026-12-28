//! The worker mode: does what is due, one job after the other.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use growthos_connect::worker::{Permissions, Services, Worker};
use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, Clock, WorkspaceId};
use growthos_gate::Error;
use growthos_runtime::records;
use growthos_store::{Store, Work};
use tokio::time::sleep;
use tracing::warn;

/// How long it waits when nothing is due.
const IDLE: Duration = Duration::from_secs(1);
/// How long it waits after something went wrong, such as a database that is away.
const TROUBLE: Duration = Duration::from_secs(5);

/// What an agent may do now, as its record says.
struct Records;

impl Permissions for Records {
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

/// Everything that the worker of the program needs.
pub fn worker(store: Store, clock: Arc<dyn Clock>) -> Worker {
    Worker {
        store,
        workspace: WorkspaceId::FIRST,
        clock,
        // No outside service is connected yet, so whatever is approved is given up, and the owner
        // reads that it did not happen.
        services: Services::default(),
        permissions: Arc::new(Records),
    }
}

/// Works until it is asked to stop. What it does at that moment it finishes first, because an action
/// that was started and not finished is one of which nobody knows whether it was done.
pub async fn work(worker: &Worker, mut stop: Pin<&mut impl Future<Output = ()>>) {
    loop {
        let wait = match worker.next().await {
            Ok(true) => Duration::ZERO,
            Ok(false) => IDLE,
            Err(error) => {
                warn!("a job is tried again later: {error}");
                TROUBLE
            }
        };
        tokio::select! {
            biased;
            () = &mut stop => return,
            () = sleep(wait) => {}
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::future::ready;
    use std::pin::pin;

    use growthos_runtime::example;
    use growthos_store::testing::TestDatabase;
    use time::OffsetDateTime;
    use uuid::Uuid;

    use super::*;

    /// Long after every example question.
    struct NextYear(OffsetDateTime);

    impl Clock for NextYear {
        fn now(&self) -> OffsetDateTime {
            self.0 + time::Duration::days(365)
        }
    }

    async fn with_example(database: &TestDatabase) -> Worker {
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let now = OffsetDateTime::now_utc();
        let file = include_str!("../seed/example.json");
        assert!(example::add(&mut work, file, now).await.unwrap());
        work.commit().await.unwrap();
        Worker {
            workspace,
            ..worker(store.clone(), Arc::new(NextYear(now)))
        }
    }

    async fn done(worker: &Worker) -> (i64, i64) {
        let mut work = worker.store.begin(worker.workspace).await.unwrap();
        sqlx::query_as("select count(done_at), count(*) from app.jobs")
            .fetch_one(work.connection())
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn a_stop_waits_for_the_job_that_is_being_done_and_for_no_other() {
        let database = TestDatabase::new().await;
        let worker = with_example(&database).await;
        let (before, all) = done(&worker).await;
        assert!(before == 0 && all > 1);
        work(&worker, pin!(ready(()))).await;
        assert_eq!(done(&worker).await, (1, all));
    }

    #[tokio::test]
    async fn what_an_agent_may_do_is_what_its_record_says() {
        let database = TestDatabase::new().await;
        let worker = with_example(&database).await;
        let mut work = worker.store.begin(worker.workspace).await.unwrap();
        let clara = records::agents(&mut work).await.unwrap().remove(0);
        let may = Records.of(&mut work, clara.id).await.unwrap();
        assert_eq!(may, Some(Permission::Ask));
        let nobody = Uuid::nil().into();
        assert_eq!(Records.of(&mut work, nobody).await.unwrap(), None);
    }
}
