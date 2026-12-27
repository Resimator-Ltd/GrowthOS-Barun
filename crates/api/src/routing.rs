//! How a route gets into the api: only with a guard that says who may use it.

use axum::extract::Request;
use axum::middleware::{Next, from_fn};
use axum::response::{IntoResponse, Response};
use utoipa::openapi::{Content, OpenApi, Ref, ResponseBuilder};
use utoipa::{PartialSchema, ToSchema};
use utoipa_axum::router::{OpenApiRouter, UtoipaMethodRouter};

use crate::problem::Problem;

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

/// Nobody can sign in until step 0.5, so for now this refuses everyone.
async fn only_the_owner(_request: Request, _next: Next) -> Response {
    Problem::not_signed_in().into_response()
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

    /// Puts every route under `prefix`, and describes them in `document`.
    pub(crate) fn finish(self, prefix: &str, document: OpenApi) -> (axum::Router, OpenApi) {
        let (router, mut document) = OpenApiRouter::with_openapi(document)
            .nest(prefix, self.routes)
            .split_for_parts();
        describe_errors(&mut document);
        (router, document)
    }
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
