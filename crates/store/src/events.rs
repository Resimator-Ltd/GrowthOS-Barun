//! Tells the open pages that something changed (D2).
//!
//! A word goes out when the transaction that it is about is saved, and never without it. It is not
//! kept anywhere (F47): it only says that a page should ask again, so whoever was not listening asks
//! for everything when it starts to listen.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use growthos_domain::{AgentId, AnswerId, QuestionId, TaskId, WorkspaceId};
use sqlx::postgres::{PgListener, PgPoolOptions};
use tokio::time::timeout;
use uuid::Uuid;

use crate::{Error, Store, Work};

/// Every database has its own.
const CHANNEL: &str = "growthos_events";

/// Says only that the way through the database works.
const BEAT: &str = "beat";

/// How often to say it.
pub const BEAT_EVERY: Duration = Duration::from_secs(5);

/// A listener that hears nothing for this long, not even a beat, has lost its connection.
const SILENCE: Duration = Duration::from_secs(12);

/// What changed. It holds nothing private, only which one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A question waits for the owner: a new one, or one whose answer was taken back.
    QuestionCreated(QuestionId),
    /// A question waits no longer: it was answered, or its time is over.
    QuestionAnswered(QuestionId),
    /// A task is somewhere else, or one of its steps is.
    TaskStep(TaskId),
    /// An agent was paused, goes on, or may do something else.
    AgentState(AgentId),
    /// Whoever looks for an answer said something.
    TalkLine(AnswerId),
    /// Everything was stopped, or a team started again.
    StopChanged,
}

impl Event {
    /// What the browser knows it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::QuestionCreated(_) => "question.created",
            Self::QuestionAnswered(_) => "question.answered",
            Self::TaskStep(_) => "task.step",
            Self::AgentState(_) => "agent.state",
            Self::TalkLine(_) => "talk.line",
            Self::StopChanged => "stop.changed",
        }
    }

    /// Which question, task, agent or answer it is about.
    #[must_use]
    pub fn about(self) -> Option<Uuid> {
        match self {
            Self::QuestionCreated(id) | Self::QuestionAnswered(id) => Some(id.into()),
            Self::TaskStep(id) => Some(id.into()),
            Self::AgentState(id) => Some(id.into()),
            Self::TalkLine(id) => Some(id.into()),
            Self::StopChanged => None,
        }
    }
}

/// An event and the workspace it happened in, as it travels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Told {
    pub workspace: WorkspaceId,
    pub event: Event,
}

impl fmt::Display for Told {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {}",
            Uuid::from(self.workspace),
            self.event.name()
        )?;
        match self.event.about() {
            Some(id) => write!(formatter, " {id}"),
            None => Ok(()),
        }
    }
}

/// Another version of the program said something that this one does not know.
#[derive(Debug)]
pub struct Unknown;

impl FromStr for Told {
    type Err = Unknown;

    fn from_str(text: &str) -> Result<Self, Unknown> {
        let words: Vec<_> = text.split(' ').collect();
        let id = |word: &str| word.parse::<Uuid>().map_err(|_| Unknown);
        let (workspace, event) = match words[..] {
            [workspace, "question.created", question] => {
                (workspace, Event::QuestionCreated(id(question)?.into()))
            }
            [workspace, "question.answered", question] => {
                (workspace, Event::QuestionAnswered(id(question)?.into()))
            }
            [workspace, "task.step", task] => (workspace, Event::TaskStep(id(task)?.into())),
            [workspace, "agent.state", agent] => (workspace, Event::AgentState(id(agent)?.into())),
            [workspace, "talk.line", answer] => (workspace, Event::TalkLine(id(answer)?.into())),
            [workspace, "stop.changed"] => (workspace, Event::StopChanged),
            _ => return Err(Unknown),
        };
        Ok(Self {
            workspace: id(workspace)?.into(),
            event,
        })
    }
}

/// Tells every open page of this workspace, once `work` is saved.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn tell(work: &mut Work, event: Event) -> Result<(), Error> {
    let told = Told {
        workspace: work.workspace,
        event,
    };
    sqlx::query("select pg_notify($1, $2)")
        .bind(CHANNEL)
        .bind(told.to_string())
        .execute(work.connection())
        .await?;
    Ok(())
}

/// Hears what is told in every workspace, on a connection of its own.
#[derive(Debug)]
pub struct Listener(PgListener);

impl Store {
    /// Lets every listener know that it still hears. Whoever listens calls this every
    /// [`BEAT_EVERY`], because a connection can be lost without a word.
    ///
    /// # Errors
    ///
    /// The database refuses or cannot be reached.
    pub async fn beat(&self) -> Result<(), Error> {
        sqlx::query("select pg_notify($1, $2)")
            .bind(CHANNEL)
            .bind(BEAT)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Starts to listen. Everything that is saved from now on is heard.
    ///
    /// # Errors
    ///
    /// The database refuses or cannot be reached.
    pub async fn listen(&self) -> Result<Listener, Error> {
        // Not from the pool of the store: it would hold one of those for ever.
        let own = PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(crate::PATIENCE)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(self.pool.connect_options().as_ref().clone())
            .await?;
        let mut listener = PgListener::connect_with(&own).await?;
        listener.eager_reconnect(false);
        listener.listen(CHANNEL).await?;
        Ok(Listener(listener))
    }
}

impl Listener {
    /// Waits for the next event. Nothing means that the connection was lost, and that some may never
    /// be heard. Then this listener is of no use any more.
    ///
    /// # Errors
    ///
    /// The database refuses or cannot be reached.
    pub async fn next(&mut self) -> Result<Option<Told>, Error> {
        loop {
            let Ok(heard) = timeout(SILENCE, self.0.try_recv()).await else {
                return Ok(None);
            };
            let Some(heard) = heard? else {
                return Ok(None);
            };
            if let Ok(told) = heard.payload().parse() {
                return Ok(Some(told));
            }
        }
    }
}
