//! HTTP routes, sign-in, sessions and live events.

mod health;
pub mod problem;
pub mod routing;

use std::future::Future;
use std::io;

use tokio::net::TcpListener;
use utoipa::openapi::OpenApi;
use utoipa_axum::routes;

use crate::routing::{Api, App, Guarded};

/// Every route of the api.
fn app() -> App {
    Api::new()
        .route(Guarded::open(routes!(health::health)))
        .finish()
}

/// The document that describes the api. The TypeScript client is made from it (D5).
#[must_use]
pub fn document() -> OpenApi {
    app().into_document()
}

/// Answers requests on `listener` until `stop` completes. Open requests then get a few seconds to
/// finish, and the ones that do not are cut off, so that one slow client cannot keep it running.
///
/// # Errors
///
/// Returns an error if the server cannot go on accepting connections.
pub async fn serve(
    listener: TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    app().serve(listener, stop).await
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::Request;
    use serde_json::{Value, json};

    use super::*;

    #[utoipa::path(get, path = "/mine", responses((status = 200)))]
    async fn mine() -> &'static str {
        "only for the owner"
    }

    #[utoipa::path(get, path = "/broken", responses((status = 200)))]
    async fn broken() -> &'static str {
        panic!("the password is 1234")
    }

    async fn ask(method: &str, path: &str) -> (u16, Value) {
        let app = Api::new()
            .route(Guarded::owner(routes!(mine)))
            .route(Guarded::open(routes!(broken)))
            .finish();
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

    #[tokio::test]
    async fn a_route_for_the_owner_refuses_everyone_else() {
        let (status, body) = ask("GET", "/api/v1/mine").await;
        assert_eq!(status, 401);
        assert_eq!(body["type"], "not-signed-in");
        // A method the route does not take never reaches it, so there is nothing to guard.
        assert_eq!(ask("POST", "/api/v1/mine").await.0, 405);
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
