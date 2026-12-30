//! HTTP routes, sign-in, sessions and live events.

mod access;
mod agents;
mod asking;
pub mod auth;
mod body;
mod chart;
mod connection;
mod events;
mod health;
mod map;
mod memory;
mod models;
mod now;
mod overview;
mod plan;
pub mod problem;
mod questions;
pub mod routing;
mod settings;
mod stop;
mod tasks;
mod visitor;

use std::future::Future;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use axum::http::Uri;
use growthos_connect::providers::Connects;
use growthos_connect::vault::Vault;
use growthos_domain::Clock;
use growthos_domain::models::Models;
use growthos_store::Store;
use tokio::net::TcpListener;
use tokio::sync::{Notify, mpsc, oneshot};
use tokio::time::timeout;
use utoipa::openapi::OpenApi;
use utoipa_axum::routes;

use crate::auth::mail::Mailer;
use crate::auth::{Limit, Sending};
use crate::events::News;
use crate::routing::{Api, App, Guarded};
use crate::visitor::Proxies;

/// How many asked sign-in links may wait for the mail service. There is one owner.
const WAITING_LINKS: usize = 32;

/// How long the last links may take to be sent when the program stops.
const LAST_LINKS: Duration = Duration::from_secs(3);

/// Every route of the api.
fn app() -> App {
    Api::new()
        .route(Guarded::open(routes!(health::health)))
        .route(Guarded::open(routes!(auth::send_link)))
        .route(Guarded::open(routes!(auth::start_session)))
        .route(Guarded::owner(routes!(auth::end_session)))
        .route(Guarded::owner(routes!(events::events)))
        .route(Guarded::owner(routes!(overview::overview)))
        .route(Guarded::owner(routes!(
            settings::settings,
            settings::change_settings
        )))
        .route(Guarded::owner(routes!(stop::stop_state, stop::stop_all)))
        .route(Guarded::owner(routes!(stop::start_team)))
        .route(Guarded::owner(routes!(questions::inbox)))
        .route(Guarded::owner(routes!(questions::question)))
        .route(Guarded::owner(routes!(questions::answer)))
        .route(Guarded::owner(routes!(questions::undo)))
        .route(Guarded::owner(routes!(chart::chart)))
        .route(Guarded::owner(routes!(map::map)))
        .route(Guarded::owner(routes!(plan::business_plan)))
        .route(Guarded::owner(routes!(plan::set_goal)))
        .route(Guarded::owner(routes!(now::pause_business)))
        .route(Guarded::owner(routes!(now::resume_business)))
        .route(Guarded::owner(routes!(now::set_focus)))
        .route(Guarded::owner(routes!(now::undo_focus)))
        .route(Guarded::owner(routes!(access::access)))
        .route(Guarded::owner(routes!(access::set_limit)))
        .route(Guarded::owner(routes!(access::connect)))
        .route(Guarded::owner(routes!(access::replace_key)))
        .route(Guarded::owner(routes!(models::models)))
        .route(Guarded::owner(routes!(
            models::agent_models,
            models::change_models
        )))
        .route(Guarded::owner(routes!(models::undo_models)))
        .route(Guarded::owner(routes!(memory::memory)))
        .route(Guarded::owner(routes!(memory::correct, memory::delete)))
        .route(Guarded::owner(routes!(memory::restore)))
        .route(Guarded::owner(routes!(memory::right)))
        .route(Guarded::owner(routes!(memory::both_right)))
        .route(Guarded::owner(routes!(memory::lesson)))
        .route(Guarded::owner(routes!(agents::agent, agents::change_agent)))
        .route(Guarded::owner(routes!(agents::pause)))
        .route(Guarded::owner(routes!(agents::resume)))
        .route(Guarded::owner(routes!(asking::who_answers, asking::ask)))
        .route(Guarded::owner(routes!(asking::talk)))
        .route(Guarded::owner(routes!(asking::make_task)))
        .route(Guarded::owner(routes!(
            asking::asked_back,
            asking::ask_back
        )))
        .route(Guarded::owner(routes!(tasks::task)))
        .route(Guarded::owner(routes!(tasks::send_back)))
        .route(Guarded::owner(routes!(tasks::undo_send_back)))
        .route(Guarded::owner(routes!(tasks::try_again)))
        .finish()
}

/// The document that describes the api. The TypeScript client is made from it (D5).
#[must_use]
pub fn document() -> OpenApi {
    app().into_document()
}

/// What differs from one place to another.
#[derive(Clone)]
pub struct Settings {
    public_url: String,
    owner_email: String,
    proxies: Proxies,
}

impl Settings {
    /// `public_url` is where the owner opens the page, and the sign-in link starts with it.
    /// `owner_email` is the only address that can sign in. `proxies` names what stands between the
    /// visitors and the api, as addresses or networks with commas between.
    ///
    /// # Errors
    ///
    /// Returns what is wrong, without repeating it.
    pub fn new(public_url: &str, owner_email: &str, proxies: &str) -> Result<Self, &'static str> {
        let address: Uri = public_url
            .parse()
            .map_err(|_| "the public address makes no sense")?;
        let local = matches!(address.host(), Some("localhost" | "127.0.0.1"));
        match address.scheme_str() {
            Some("https") => {}
            // The cookie is only kept over https, except on this machine.
            Some("http") if local => {}
            _ => return Err("the public address must start with https://"),
        }
        if address.path_and_query().is_some_and(|rest| rest != "/") || public_url.contains('#') {
            return Err("the public address must be a host and nothing after it");
        }
        if !auth::is_address(owner_email) {
            return Err("the address of the owner is not an email address");
        }
        let proxies = Proxies::new(proxies).ok_or("the list of proxies makes no sense")?;
        // The api itself speaks no https, so something in front of it does. Not knowing what would
        // make every visitor look the same, and a stranger could lock the owner out.
        if !local && proxies.is_empty() {
            return Err("the proxy in front of the api must be named");
        }
        Ok(Self {
            proxies,
            public_url: public_url.trim_end_matches('/').to_owned(),
            owner_email: owner_email.to_owned(),
        })
    }
}

/// The api with everything it works with.
pub struct Server {
    /// The database, brought up to date.
    pub store: Store,
    /// What time it is.
    pub clock: Arc<dyn Clock>,
    /// Sends the sign-in link.
    pub mailer: Arc<dyn Mailer>,
    /// The models that the owner can choose from. No route asks one of them.
    pub models: Arc<dyn Models>,
    /// The providers of models that the owner can connect. Their keys are tried and put into the vault here, and used
    /// by the worker alone.
    pub connects: Vec<Arc<dyn Connects>>,
    pub vault: Vault,
    /// What differs from one place to another.
    pub settings: Settings,
}

/// What the routes share.
type Shared = Arc<Inner>;

struct Inner {
    store: Store,
    clock: Arc<dyn Clock>,
    models: Arc<dyn Models>,
    connects: Vec<Arc<dyn Connects>>,
    vault: Vault,
    limit: Limit,
    proxies: Proxies,
    links: mpsc::Sender<String>,
    /// A stop holds, and what was approved before it is not refused yet.
    unsure: Arc<Notify>,
    news: News,
}

impl Server {
    /// Makes sure that the owner is known, before anyone can ask to sign in.
    ///
    /// # Errors
    ///
    /// Returns an error if the database refuses or cannot be reached.
    pub async fn into_prepared(self) -> Result<Prepared, growthos_store::Error> {
        auth::know_owner(&self.store, &self.settings.owner_email).await?;
        Ok(Prepared(self))
    }
}

/// A server that knows its owner, so it can start.
pub struct Prepared(Server);

impl Prepared {
    /// The vault that it was given.
    #[must_use]
    pub const fn vault(&self) -> &Vault {
        &self.0.vault
    }

    /// Answers requests on `listener` until `stop` completes. Open requests then get a few seconds
    /// to finish, and the ones that do not are cut off, so that one slow client cannot keep it
    /// running. Sign-in links that were asked for get a few seconds as well.
    ///
    /// # Errors
    ///
    /// Returns an error if the server cannot go on accepting connections.
    pub async fn serve(
        self,
        listener: TcpListener,
        stop: impl Future<Output = ()> + Send + 'static,
    ) -> io::Result<()> {
        let Self(server) = self;
        let (links, asked) = mpsc::channel(WAITING_LINKS);
        let sending = tokio::spawn(auth::send_links(
            Sending {
                store: server.store.clone(),
                clock: server.clock.clone(),
                mailer: server.mailer,
                public_url: server.settings.public_url.into(),
            },
            asked,
        ));
        let unsure = Arc::new(Notify::new());
        let settling = tokio::spawn(stop::settle(
            server.store.clone(),
            server.clock.clone(),
            unsure.clone(),
        ));
        let news = News::default();
        let (last_word, over) = oneshot::channel::<()>();
        let listening = tokio::spawn(events::listen(server.store.clone(), news.clone(), over));
        // Before the server waits for the open requests, because a stream does not end by itself.
        let stop = async move {
            stop.await;
            drop(last_word);
        };
        let shared = Arc::new(Inner {
            store: server.store,
            clock: server.clock,
            models: server.models,
            connects: server.connects,
            vault: server.vault,
            limit: Limit::default(),
            proxies: server.settings.proxies,
            links,
            unsure,
            news,
        });
        let result = app().serve(shared, listener, stop).await;
        settling.abort();
        listening.abort();
        if timeout(LAST_LINKS, sending).await.is_err() {
            tracing::warn!("stopped before every sign-in link was sent");
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::{Value, json};

    use super::*;

    #[utoipa::path(get, path = "/broken", responses((status = 200)))]
    async fn broken() -> &'static str {
        panic!("the password is 1234")
    }

    async fn ask(method: &str, path: &str) -> (u16, Value) {
        let app = Api::new().route(Guarded::open(routes!(broken))).finish();
        let request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap();
        let answer = app.answer(request).await;
        let status = answer.status().as_u16();
        let body = axum::body::to_bytes(answer.into_body(), 10_000).await;
        (status, serde_json::from_slice(&body.unwrap()).unwrap())
    }

    #[test]
    fn the_document_describes_the_error_of_every_route() {
        let document = serde_json::to_value(document()).unwrap();
        let paths = document["paths"].as_object().unwrap();
        assert!(!paths.is_empty());
        for (path, operations) in paths {
            for (method, operation) in operations.as_object().unwrap() {
                assert_eq!(
                    operation["responses"]["default"]["content"]["application/problem+json"]["schema"]
                        ["$ref"],
                    "#/components/schemas/Problem",
                    "{method} {path}"
                );
            }
        }
        let problem = &document["components"]["schemas"]["Problem"];
        assert_eq!(problem["required"], json!(["type", "title", "action"]));
    }

    #[tokio::test]
    async fn a_failure_tells_nothing_about_its_cause() {
        let (status, body) = ask("GET", "/api/v1/broken").await;
        assert_eq!(status, 500);
        assert_eq!(
            body,
            json!({
                "type": "server-error",
                "title": "The server could not do this",
                "action": "Try again in a few minutes.",
            })
        );
    }
}
