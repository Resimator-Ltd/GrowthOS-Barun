//! How a route gets into the api: only with a guard that says who may use it.
//!
//! The router itself never leaves this file, so nothing else can add a route to it.

use std::any::Any;
use std::future::Future;
use std::io;
use std::time::Duration;

use axum::Extension;
use axum::extract::DefaultBodyLimit;
use axum::middleware::from_fn;
use axum::response::{IntoResponse, Response};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::time::sleep;
use tower_http::catch_panic::CatchPanicLayer;
use utoipa::openapi::{Content, Info, OpenApi, Paths, Ref, ResponseBuilder};
use utoipa::{PartialSchema, ToSchema};
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouter};

use crate::Shared;
use crate::auth::only_the_owner;
use crate::connection::{Caller, Limited};
use crate::problem::Problem;

/// Where every route is.
const PREFIX: &str = "/api/v1";

/// Everything the page sends is a few words. A route that needs more says so itself.
const LARGEST_BODY: usize = 16 * 1024;

/// How long open requests may take to finish after the program is asked to stop. A host usually
/// kills a program that takes longer than ten seconds.
const LAST_REQUESTS: Duration = Duration::from_secs(3);

/// Routes together with who may use them. There is no way to make one without choosing.
pub struct Guarded(UtoipaMethodRouter);

impl Guarded {
    /// For anyone, without signing in. Only for what has to work before that.
    #[must_use]
    pub fn open(routes: UtoipaMethodRouter) -> Self {
        Self(routes)
    }

    /// For the signed in owner. Anyone else is refused before the route sees the request.
    #[must_use]
    pub fn owner((schemas, paths, routes): UtoipaMethodRouter) -> Self {
        Self((schemas, paths, routes.layer(from_fn(only_the_owner))))
    }
}

/// The routes of the api. It takes nothing but [`Guarded`] ones, so a route that was given no guard
/// does not compile.
#[derive(Default)]
pub struct Api {
    routes: OpenApiRouter,
}

impl Api {
    /// An api with no routes.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds routes with their guard.
    #[must_use]
    pub fn route(self, Guarded(routes): Guarded) -> Self {
        Self {
            routes: self.routes.routes(routes),
        }
    }

    /// Closes the list of routes, and describes them.
    pub(crate) fn finish(self) -> App {
        let document = OpenApi::new(Info::new("Growth OS", "1"), Paths::new());
        let (router, mut document) = OpenApiRouter::with_openapi(document)
            .nest(PREFIX, self.routes)
            .split_for_parts();
        describe_errors(&mut document);
        App {
            router: with_problems(router),
            document,
        }
    }
}

/// The finished api. It answers requests and takes no more routes.
pub(crate) struct App {
    router: axum::Router,
    document: OpenApi,
}

impl App {
    /// The document that describes the routes.
    pub(crate) fn into_document(self) -> OpenApi {
        self.document
    }

    /// See [`crate::Server::serve`].
    pub(crate) async fn serve(
        self,
        shared: Shared,
        listener: TcpListener,
        stop: impl Future<Output = ()> + Send + 'static,
    ) -> io::Result<()> {
        let (stopping, asked_to_stop) = oneshot::channel();
        let limited = Limited::new(listener, shared.proxies.clone());
        let service = self
            .router
            .layer(Extension(shared))
            .layer(DefaultBodyLimit::max(LARGEST_BODY))
            .into_make_service_with_connect_info::<Caller>();
        let server = axum::serve(limited, service).with_graceful_shutdown(async move {
            stop.await;
            let _ = stopping.send(());
        });
        tokio::select! {
            result = server => result,
            () = async {
                let _ = asked_to_stop.await;
                sleep(LAST_REQUESTS).await;
            } => Ok(()),
        }
    }

    /// Answers one request without a connection.
    #[cfg(test)]
    pub(crate) async fn answer(self, request: axum::extract::Request) -> Response {
        use tower::ServiceExt;

        match self.router.oneshot(request).await {
            Ok(answer) => answer,
            Err(never) => match never {},
        }
    }
}

/// Makes everything that is not an answer from a route a [`Problem`].
fn with_problems(router: axum::Router) -> axum::Router {
    router
        .fallback(async || Problem::not_found())
        .method_not_allowed_fallback(async || Problem::wrong_method())
        .layer(CatchPanicLayer::custom(
            // The panic itself is in the log, and stays there.
            |_: Box<dyn Any + Send>| -> Response { Problem::server_error().into_response() },
        ))
}

/// Says in the document that every route may answer with a [`Problem`], so that no route has to.
fn describe_errors(document: &mut OpenApi) {
    let mut schemas = vec![(Problem::name().into_owned(), Problem::schema())];
    <Problem as ToSchema>::schemas(&mut schemas);
    let components = document.components.get_or_insert_default();
    components.schemas.extend(schemas);

    let problem = ResponseBuilder::new()
        .description("What went wrong, and what to do about it.")
        .content(
            "application/problem+json",
            Content::new(Some(Ref::from_schema_name(Problem::name()))),
        )
        .build();
    for path in document.paths.paths.values_mut() {
        let operations = [
            &mut path.get,
            &mut path.put,
            &mut path.post,
            &mut path.patch,
            &mut path.delete,
        ];
        for operation in operations.into_iter().flatten() {
            operation
                .responses
                .responses
                .insert("default".to_owned(), problem.clone().into());
        }
    }
}
