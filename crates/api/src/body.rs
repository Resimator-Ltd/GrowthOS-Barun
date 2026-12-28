//! Reading what the browser sends.

use std::time::Duration;

use axum::extract::{FromRequest, FromRequestParts, Path, Request};
use axum::http::request::Parts;
use serde::de::DeserializeOwned;
use tokio::time::timeout;
use uuid::Uuid;

use crate::problem::Problem;

/// How long the browser may take to send a few words.
const SLOWEST_BODY: Duration = Duration::from_secs(5);

/// The body of a request as JSON. One that cannot be read is answered with a [`Problem`], which
/// axum's own reader does not do.
pub(crate) struct Body<T>(pub(crate) T);

impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Body<T> {
    type Rejection = Problem;

    async fn from_request(request: Request, state: &S) -> Result<Self, Problem> {
        let read = axum::Json::<T>::from_request(request, state);
        match timeout(SLOWEST_BODY, read).await {
            Ok(Ok(axum::Json(body))) => Ok(Self(body)),
            // It is not what was asked for, too large, or it never came in full.
            Ok(Err(_)) | Err(_) => Err(Problem::unreadable()),
        }
    }
}

/// The id in a path. Whatever cannot be one belongs to nothing, so it is answered like an unknown one.
pub(crate) struct Id(pub(crate) Uuid);

impl<S: Send + Sync> FromRequestParts<S> for Id {
    type Rejection = Problem;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Problem> {
        match Path::<Uuid>::from_request_parts(parts, state).await {
            Ok(Path(id)) => Ok(Self(id)),
            Err(_) => Err(Problem::not_found()),
        }
    }
}
