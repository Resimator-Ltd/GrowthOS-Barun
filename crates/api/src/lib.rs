//! HTTP routes, sign-in, sessions and live events.

use std::future::Future;
use std::io;

use axum::Router;
use tokio::net::TcpListener;

/// Answers requests on `listener` until `stop` completes, then lets open requests finish.
///
/// # Errors
///
/// Returns an error if the server cannot go on accepting connections.
pub async fn serve(
    listener: TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    axum::serve(listener, Router::new())
        .with_graceful_shutdown(stop)
        .await
}
