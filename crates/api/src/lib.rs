//! HTTP routes, sign-in, sessions and live events.

use std::future::Future;
use std::io;
use std::time::Duration;

use axum::Router;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::time::sleep;

/// How long open requests may take to finish after the program is asked to stop. A host usually
/// kills a program that takes longer than ten seconds.
const LAST_REQUESTS: Duration = Duration::from_secs(3);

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
    let (stopping, asked_to_stop) = oneshot::channel();
    let server = axum::serve(listener, Router::new()).with_graceful_shutdown(async move {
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
