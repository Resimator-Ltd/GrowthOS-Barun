//! Does what is due: runs approved actions, and ends questions that got no answer.

use std::collections::HashMap;
use std::marker::PhantomData;
use std::pin::Pin;
use std::sync::Arc;

use growthos_domain::gate::Permission;
use growthos_domain::{ActionId, AgentId, Clock, WorkspaceId};
use growthos_gate::{self as gate, Action, Ended, Error, Reversal};
use growthos_store::jobs::{self, Job};
use growthos_store::{Store, Work};
use time::Duration;

use crate::{Does, Trouble};

/// How long until a job that came too early is tried again.
const SOON: Duration = Duration::seconds(30);
/// The longest wait after a job that keeps failing.
const LONGEST: Duration = Duration::minutes(10);

type Later<'a, T> = Pin<Box<dyn Future<Output = Result<T, Error>> + Send + 'a>>;

/// Tells what an agent may do at this moment. Nothing when there is no such agent any more.
pub trait Permissions: Send + Sync {
    fn of<'a>(&'a self, work: &'a mut Work, agent: AgentId) -> Later<'a, Option<Permission>>;
}

/// Runs one kind of action. Says how it ended.
trait Runs: Send + Sync {
    fn run<'a>(
        &'a self,
        store: &'a Store,
        workspace: WorkspaceId,
        action: ActionId,
        clock: &'a dyn Clock,
    ) -> Later<'a, Ended>;
}

fn ended<D, F>(result: &Result<D, Trouble<F>>) -> Ended {
    match result {
        Ok(_) => Ended::Done,
        Err(Trouble::NotDone(_)) => Ended::Failed,
        Err(Trouble::Unsure(_)) => Ended::Lost,
    }
}

struct Doing<A, S>(Arc<S>, PhantomData<fn() -> A>);
struct Reversing<A, S>(Arc<S>, PhantomData<fn() -> A>);

impl<A, S> Runs for Doing<A, S>
where
    A: Action + Send + 'static,
    S: Does<A> + Send + Sync,
    S::Done: Send,
    S::Failure: Send,
{
    fn run<'a>(
        &'a self,
        store: &'a Store,
        workspace: WorkspaceId,
        action: ActionId,
        clock: &'a dyn Clock,
    ) -> Later<'a, Ended> {
        Box::pin(async move {
            let approved = gate::start::<A>(store, workspace, action, clock.now()).await?;
            Ok(ended(&self.0.run(approved).await))
        })
    }
}

impl<A, S> Runs for Reversing<A, S>
where
    A: Action + Send + 'static,
    S: Does<Reversal<A>> + Send + Sync,
    S::Done: Send,
    S::Failure: Send,
{
    fn run<'a>(
        &'a self,
        store: &'a Store,
        workspace: WorkspaceId,
        action: ActionId,
        clock: &'a dyn Clock,
    ) -> Later<'a, Ended> {
        Box::pin(async move {
            let approved = gate::start_reversal::<A>(store, workspace, action, clock.now()).await?;
            Ok(ended(&self.0.run(approved).await))
        })
    }
}

/// Which service does which kind of action.
#[derive(Default)]
pub struct Services {
    /// By kind, and whether it takes one back.
    by_kind: HashMap<(&'static str, bool), Box<dyn Runs>>,
}

impl Services {
    /// Adds a service that does an action which cannot be taken back. It must answer or give up well
    /// within [`jobs::LEASE`].
    #[must_use]
    pub fn does<A, S>(mut self, service: &Arc<S>) -> Self
    where
        A: Action + Send + 'static,
        S: Does<A> + Send + Sync + 'static,
        <S as Does<A>>::Done: Send,
        <S as Does<A>>::Failure: Send,
    {
        const {
            assert!(
                !A::REVERSIBLE,
                "this action needs a service that reverses it"
            )
        }
        let runs = Doing::<A, S>(service.clone(), PhantomData);
        self.by_kind.insert((A::KIND, false), Box::new(runs));
        self
    }

    /// Adds a service that does an action and can take it back. Both must answer or give up well
    /// within [`jobs::LEASE`].
    #[must_use]
    pub fn does_and_reverses<A, S>(mut self, service: &Arc<S>) -> Self
    where
        A: Action + Send + 'static,
        S: Does<A> + Does<Reversal<A>> + Send + Sync + 'static,
        <S as Does<A>>::Done: Send,
        <S as Does<A>>::Failure: Send,
        <S as Does<Reversal<A>>>::Done: Send,
        <S as Does<Reversal<A>>>::Failure: Send,
    {
        const { assert!(A::REVERSIBLE, "this action cannot be taken back") }
        let runs = Doing::<A, S>(service.clone(), PhantomData);
        self.by_kind.insert((A::KIND, false), Box::new(runs));
        let runs = Reversing::<A, S>(service.clone(), PhantomData);
        self.by_kind.insert((A::KIND, true), Box::new(runs));
        self
    }
}

/// Does what is due in one workspace.
pub struct Worker {
    pub store: Store,
    pub workspace: WorkspaceId,
    pub clock: Arc<dyn Clock>,
    pub services: Services,
    pub permissions: Arc<dyn Permissions>,
}

impl Worker {
    /// Does one job that is due. Says whether there was one.
    ///
    /// # Errors
    ///
    /// The database refuses or cannot be reached. The job is then delivered again.
    pub async fn next(&self) -> Result<bool, Error> {
        let Some(job) = jobs::take(&self.store, self.workspace, self.clock.now()).await? else {
            return Ok(false);
        };
        self.deliver(&job).await?;
        Ok(true)
    }

    /// Does a job that was taken. The same job may come twice.
    ///
    /// # Errors
    ///
    /// The database refuses or cannot be reached. The job is then delivered again.
    pub async fn deliver(&self, job: &Job) -> Result<(), Error> {
        let done = match job.kind.as_str() {
            gate::RUN => self.run(job).await,
            gate::DEADLINE => self.end_question(job).await,
            // Nobody here knows the word. A newer version of the program may.
            _ => Err(Error::TooEarly),
        };
        match done {
            Ok(()) => Ok(()),
            Err(Error::TooEarly | Error::Stopped) => self.later(job, SOON).await,
            Err(error) => {
                let doubled = 1_i64 << job.attempts.clamp(0, 10);
                // If this fails too, the lease runs out and the job comes back.
                let _ = self
                    .later(job, Duration::seconds(doubled).min(LONGEST))
                    .await;
                Err(error)
            }
        }
    }

    async fn run(&self, job: &Job) -> Result<(), Error> {
        let action = ActionId::from(job.subject);
        let mut work = self.store.begin(self.workspace).await?;
        let look = gate::look(&mut work, action).await?;
        drop(work);
        let ran = match self
            .services
            .by_kind
            .get(&(look.kind.as_str(), look.reversal))
        {
            Some(runs) => {
                runs.run(&self.store, self.workspace, action, &*self.clock)
                    .await
            }
            None => Err(Error::Unknown),
        };
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        let ran = match ran {
            Err(Error::Changed | Error::Payload) => {
                gate::give_up_due(&mut work, action, "changed", now).await
            }
            Err(Error::StillThere) => {
                gate::give_up_due(&mut work, action, "still_there", now).await
            }
            Err(Error::Unknown) => gate::give_up_due(&mut work, action, "no_service", now).await,
            Err(Error::TooLate) => {
                let permission = self.permission(&mut work, look.agent).await?;
                gate::ask_again(&mut work, action, permission, now)
                    .await
                    .map(|_| ())
            }
            Ok(how) => gate::finish(&mut work, action, how, now).await,
            Err(error) => Err(error),
        };
        match ran {
            Ok(()) => {}
            Err(Error::NotApproved) => {
                // It was taken back, or it ran before. While it runs this job stays, to notice
                // when whoever runs it is gone.
                match gate::lost(&mut work, action, now).await {
                    Ok(()) | Err(Error::NotApproved) => {}
                    Err(error) => return Err(error),
                }
            }
            Err(error) => return Err(error),
        }
        jobs::finish(&mut work, job, now).await?;
        Ok(work.commit().await?)
    }

    async fn end_question(&self, job: &Job) -> Result<(), Error> {
        let question = job.subject.into();
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        let agent = gate::asked_by(&mut work, question).await?;
        let permission = self.permission(&mut work, agent).await?;
        match gate::expire(&mut work, question, permission, now).await {
            Ok(_) | Err(Error::NotOpen) => {}
            Err(error) => return Err(error),
        }
        jobs::finish(&mut work, job, now).await?;
        Ok(work.commit().await?)
    }

    /// An agent that is gone may do nothing alone.
    async fn permission(&self, work: &mut Work, agent: AgentId) -> Result<Permission, Error> {
        let permission = self.permissions.of(work, agent).await?;
        Ok(permission.unwrap_or(Permission::Suggest))
    }

    async fn later(&self, job: &Job, wait: Duration) -> Result<(), Error> {
        let mut work = self.store.begin(self.workspace).await?;
        jobs::later(&mut work, job, self.clock.now() + wait).await?;
        Ok(work.commit().await?)
    }
}
