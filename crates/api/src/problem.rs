//! The one shape of every error the api answers with.

use axum::Json;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use utoipa::ToSchema;

/// What went wrong, in a word the app can act on.
#[derive(Clone, Copy, Debug, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ProblemType {
    /// The request came without a session.
    NotSignedIn,
    /// Nothing answers at this address, or not to this method.
    NotFound,
    /// The server failed. The cause is in its log, never in the answer.
    ServerError,
}

/// An error, in words for the owner (R-37). It never holds an internal id, a stack trace or a secret.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Problem {
    #[serde(skip)]
    status: StatusCode,
    r#type: ProblemType,
    /// What happened.
    title: &'static str,
    /// What to do about it.
    action: &'static str,
}

impl Problem {
    /// The request came without a session.
    #[must_use]
    pub fn not_signed_in() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            r#type: ProblemType::NotSignedIn,
            title: "You are not signed in",
            action: "Sign in, then try again.",
        }
    }

    /// Nothing answers at this address.
    #[must_use]
    pub fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            r#type: ProblemType::NotFound,
            title: "There is nothing at this address",
            action: "Check the address, then try again.",
        }
    }

    /// The address is right, and does not take this method.
    #[must_use]
    pub fn wrong_method() -> Self {
        Self {
            status: StatusCode::METHOD_NOT_ALLOWED,
            ..Self::not_found()
        }
    }

    /// The server failed.
    #[must_use]
    pub fn server_error() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            r#type: ProblemType::ServerError,
            title: "The server could not do this",
            action: "Try again in a few minutes.",
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let kind = HeaderValue::from_static("application/problem+json");
        (self.status, [(CONTENT_TYPE, kind)], Json(self)).into_response()
    }
}
