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
    /// The request does not have the shape that the document describes.
    UnreadableRequest,
    /// The text given as an email address is not one.
    NotAnEmailAddress,
    /// The sign-in link was used, is too old, or never existed.
    LinkNoLongerWorks,
    /// Too many tries to sign in from one place.
    TooManyTries,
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

    /// The request does not have the shape that the document describes.
    #[must_use]
    pub fn unreadable() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            r#type: ProblemType::UnreadableRequest,
            title: "The server could not read this",
            action: "Load the page again, then try again.",
        }
    }

    /// The text given as an email address is not one (Q10).
    #[must_use]
    pub fn not_an_email_address() -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            r#type: ProblemType::NotAnEmailAddress,
            title: "This is not an email address.",
            action: "Check the spelling.",
        }
    }

    /// The sign-in link was used, is too old, or never existed (F20).
    #[must_use]
    pub fn link_no_longer_works() -> Self {
        Self {
            status: StatusCode::GONE,
            r#type: ProblemType::LinkNoLongerWorks,
            title: "This link no longer works",
            action: "A link works for 15 minutes, once.",
        }
    }

    /// Too many tries to sign in from one place (F20).
    #[must_use]
    pub fn too_many_tries() -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            r#type: ProblemType::TooManyTries,
            title: "Too many tries.",
            action: "Wait a few minutes, then try again.",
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

/// A failure of the database. What it was goes to the log, and the answer only says that it failed.
impl From<growthos_store::Error> for Problem {
    fn from(error: growthos_store::Error) -> Self {
        tracing::error!("{error}");
        Self::server_error()
    }
}

impl From<sqlx::Error> for Problem {
    fn from(error: sqlx::Error) -> Self {
        growthos_store::Error::from(error).into()
    }
}

/// A refusal of the gate that has no words of its own. What it was goes to the log.
impl From<growthos_gate::Error> for Problem {
    fn from(error: growthos_gate::Error) -> Self {
        tracing::error!("{error}");
        Self::server_error()
    }
}
