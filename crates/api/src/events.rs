//! Tells the open pages what changed, so that they ask again (D5).

use std::convert::Infallible;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Extension;
use axum::response::Sse;
use axum::response::sse;
use futures_core::Stream;
use growthos_domain::WorkspaceId;
use growthos_store::events::{BEAT_EVERY, Event, Told};
use growthos_store::{Error, Store};
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, oneshot, watch};
use tokio::time::{interval, sleep, timeout};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::Shared;
use crate::auth::Owner;
use crate::problem::Problem;

/// How often a stream says something, and looks whether the owner is still signed in. A connection
/// that says nothing for 15 seconds is closed.
const BEAT: Duration = Duration::from_secs(5);

/// How many events may wait for a page that reads slowly. After that its stream ends.
const WAITING: usize = 64;

/// How long a page waits for the stream, when the database is not heard yet.
const PATIENCE: Duration = Duration::from_secs(2);

/// How long to wait before the next try to hear the database.
const PAUSE: Duration = Duration::from_secs(1);

/// What the database says, for every open page. Nothing is in it while the database is not heard.
#[derive(Clone, Default)]
pub(crate) struct News(Arc<watch::Sender<Option<broadcast::Sender<Told>>>>);

impl News {
    /// Every event from now on, or nothing when the database cannot be heard.
    async fn follow(&self) -> Option<broadcast::Receiver<Told>> {
        let mut news = self.0.subscribe();
        let heard = timeout(PATIENCE, news.wait_for(Option::is_some)).await;
        let news = heard.ok()?.ok()?;
        news.as_ref().map(broadcast::Sender::subscribe)
    }
}

/// Hears the database and passes on what it says, until `over`. When it may have missed something,
/// every stream ends, because a page asks for everything again when it opens a new one.
pub(crate) async fn listen(store: Store, news: News, over: oneshot::Receiver<()>) {
    let listening = async {
        loop {
            if let Err(error) = pass_on(&store, &news).await {
                tracing::warn!("the open pages do not hear what changes: {error}");
            }
            news.0.send_replace(None);
            sleep(PAUSE).await;
        }
    };
    tokio::select! {
        () = listening => {}
        _ = over => {}
    }
    news.0.send_replace(None);
}

/// Ends when the connection to the database does.
async fn pass_on(store: &Store, news: &News) -> Result<(), Error> {
    let mut listener = store.listen().await?;
    let (pages, _) = broadcast::channel(WAITING);
    news.0.send_replace(Some(pages.clone()));
    let hearing = async {
        while let Some(told) = listener.next().await? {
            // Nobody may have a page open.
            let _ = pages.send(told);
        }
        Ok(())
    };
    let beating = async {
        let mut beat = interval(BEAT_EVERY);
        loop {
            beat.tick().await;
            // When it does not get through, the listener hears nothing and ends.
            if let Err(error) = store.beat().await {
                tracing::warn!("the database was not reached: {error}");
            }
        }
    };
    tokio::select! {
        ended = hearing => ended,
        () = beating => Ok(()),
    }
}

/// What an event carries: which one changed, and nothing about it.
#[derive(Serialize, ToSchema)]
pub(crate) struct Changed {
    /// The question, the task, the agent or the answer, when the event is about one.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<String>, nullable = false)]
    id: Option<Uuid>,
}

/// Says what changed, for as long as the page is open: `question.created`, `question.answered`,
/// `task.step`, `talk.line`, `agent.state` or `stop.changed`. The page then asks for what it shows. When the
/// stream ends, something may have been missed, so the page opens it again and asks for everything.
#[utoipa::path(get, path = "/events", responses((status = 200, body = Changed, content_type = "text/event-stream")))]
pub(crate) async fn events(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
) -> Result<Sse<Lines>, Problem> {
    let news = shared
        .news
        .follow()
        .await
        .ok_or_else(Problem::server_error)?;
    let (page, lines) = mpsc::channel(1);
    tokio::spawn(write(shared, owner, news, page));
    Ok(Sse::new(Lines(lines)))
}

/// Writes one stream until the page is closed, the session is over, or an event may be lost.
async fn write(
    shared: Shared,
    owner: Owner,
    mut news: broadcast::Receiver<Told>,
    page: mpsc::Sender<sse::Event>,
) {
    let mut beat = interval(BEAT);
    loop {
        let line = tokio::select! {
            () = page.closed() => return,
            told = news.recv() => match told {
                Ok(told) if told.workspace == WorkspaceId::FIRST => line(told.event),
                Ok(_) => continue,
                Err(_) => return,
            },
            _ = beat.tick() => {
                if !matches!(owner.is_signed_in(&shared).await, Ok(true)) {
                    return;
                }
                Some(sse::Event::default().comment(""))
            }
        };
        let Some(line) = line else { return };
        if page.send(line).await.is_err() {
            return;
        }
    }
}

fn line(event: Event) -> Option<sse::Event> {
    let id = event.about();
    let line = sse::Event::default().event(event.name());
    line.json_data(Changed { id }).ok()
}

/// The lines of one stream, as they are written.
pub(crate) struct Lines(mpsc::Receiver<sse::Event>);

impl Stream for Lines {
    type Item = Result<sse::Event, Infallible>;

    fn poll_next(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        self.0.poll_recv(context).map(|line| line.map(Ok))
    }
}
