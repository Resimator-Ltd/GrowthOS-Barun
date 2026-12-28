//! Taking connections, so that no visitor can keep the others out by holding many of them.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::{Instant, Sleep, sleep};

use crate::visitor::{Proxies, one_place};

/// How much the api gives away before anyone has said who they are.
#[derive(Clone, Copy)]
struct Limits {
    /// All connections. More than one owner with a few open pages ever needs, and less than a
    /// program may open files.
    at_once: usize,
    /// The connections of one caller, unless it is a proxy of ours, which speaks for many.
    of_one_caller: usize,
    /// A connection on which no answer goes out for this long is closed. What comes in does not
    /// count: a request that arrives letter by letter would hold the connection for ever. An answer
    /// that takes longer to make belongs in a job, and a stream of events must say something more
    /// often than this.
    silence: Duration,
}

const LIMITS: Limits = Limits {
    at_once: 512,
    of_one_caller: 64,
    silence: Duration::from_secs(15),
};

type Callers = Arc<Mutex<HashMap<IpAddr, usize>>>;

pub(crate) struct Limited {
    listener: TcpListener,
    limits: Limits,
    proxies: Proxies,
    free: Arc<Semaphore>,
    callers: Callers,
}

impl Limited {
    pub(crate) fn new(listener: TcpListener, proxies: Proxies) -> Self {
        Self::with(listener, proxies, LIMITS)
    }

    fn with(listener: TcpListener, proxies: Proxies, limits: Limits) -> Self {
        Self {
            listener,
            limits,
            proxies,
            free: Arc::new(Semaphore::new(limits.at_once)),
            callers: Callers::default(),
        }
    }
}

/// Counts one more connection of this caller, unless it has its share.
fn place(callers: &Callers, proxies: &Proxies, share: usize, address: SocketAddr) -> Option<Place> {
    if proxies.know(address.ip().to_canonical()) {
        return Some(Place { counted: None });
    }
    let caller = one_place(address.ip());
    let mut counts = lock(callers);
    let held = counts.entry(caller).or_default();
    if *held >= share {
        return None;
    }
    *held += 1;
    Some(Place {
        counted: Some((caller, Arc::clone(callers))),
    })
}

fn lock(callers: &Callers) -> MutexGuard<'_, HashMap<IpAddr, usize>> {
    callers.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One connection of a caller, given back when it ends.
struct Place {
    counted: Option<(IpAddr, Callers)>,
}

impl Drop for Place {
    fn drop(&mut self) {
        let Some((caller, callers)) = &self.counted else {
            return;
        };
        let mut callers = lock(callers);
        if let Some(held) = callers.get_mut(caller) {
            *held -= 1;
            if *held == 0 {
                callers.remove(caller);
            }
        }
    }
}

impl Listener for Limited {
    type Io = Connection;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Connection, SocketAddr) {
        // The semaphore is never closed, so there is always a permit in the end.
        let permit = Arc::clone(&self.free).acquire_owned().await.ok();
        loop {
            let (stream, address) = Listener::accept(&mut self.listener).await;
            // One too many of a caller is closed at once.
            let share = self.limits.of_one_caller;
            let Some(place) = place(&self.callers, &self.proxies, share, address) else {
                continue;
            };
            let connection = Connection {
                stream,
                longest: self.limits.silence,
                silence: Box::pin(sleep(self.limits.silence)),
                answered: true,
                _place: place,
                _permit: permit,
            };
            return (connection, address);
        }
    }

    fn local_addr(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }
}

/// Where a request came from directly: the visitor, or a proxy.
#[derive(Clone, Copy)]
pub(crate) struct Caller(pub(crate) SocketAddr);

impl Connected<IncomingStream<'_, Limited>> for Caller {
    fn connect_info(stream: IncomingStream<'_, Limited>) -> Self {
        Self(*stream.remote_addr())
    }
}

pub(crate) struct Connection {
    stream: TcpStream,
    longest: Duration,
    silence: Pin<Box<Sleep>>,
    /// Nothing came in since the last answer went out.
    answered: bool,
    _place: Place,
    _permit: Option<OwnedSemaphorePermit>,
}

impl Connection {
    /// Ends the connection when the silence lasted.
    fn still_open(&mut self, context: &mut Context<'_>) -> Poll<io::Error> {
        self.silence
            .as_mut()
            .poll(context)
            .map(|()| io::ErrorKind::TimedOut.into())
    }

    fn start_again(&mut self) {
        let until = Instant::now() + self.longest;
        self.silence.as_mut().reset(until);
    }

    /// An answer went out, or it could not yet.
    fn wrote(
        &mut self,
        written: Poll<io::Result<usize>>,
        context: &mut Context<'_>,
    ) -> Poll<io::Result<usize>> {
        if written.is_pending() {
            return self.still_open(context).map(Err);
        }
        self.answered = true;
        self.start_again();
        written
    }
}

impl AsyncRead for Connection {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        // Looked at first, so that a caller who never stops sending cannot get past it.
        if let Poll::Ready(error) = self.still_open(context) {
            return Poll::Ready(Err(error));
        }
        let before = buffer.filled().len();
        let read = Pin::new(&mut self.stream).poll_read(context, buffer);
        // The first word of a request gives it the whole time, also when it came late. The words
        // after it do not, or a slow one would never end.
        if self.answered && buffer.filled().len() > before {
            self.answered = false;
            self.start_again();
        }
        read
    }
}

impl AsyncWrite for Connection {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let written = Pin::new(&mut self.stream).poll_write(context, bytes);
        self.wrote(written, context)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let written = Pin::new(&mut self.stream).poll_write_vectored(context, bytes);
        self.wrote(written, context)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use axum::Router;
    use axum::routing::get;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::time::timeout;

    use super::*;

    const REQUEST: &[u8] = b"GET / HTTP/1.1\r\nHost: x\r\n\r\n";

    async fn start(proxies: &str) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let limits = Limits {
            at_once: 20,
            of_one_caller: 5,
            silence: Duration::from_millis(500),
        };
        let limited = Limited::with(listener, Proxies::new(proxies).unwrap(), limits);
        let service = Router::new()
            .route("/", get(async || "hello"))
            .route(
                "/slow",
                get(async || {
                    sleep(Duration::from_millis(300)).await;
                    "hello"
                }),
            )
            .into_make_service_with_connect_info::<Caller>();
        tokio::spawn(async move { axum::serve(limited, service).await });
        address
    }

    /// Whether the api answers a new visitor within `patience`.
    async fn answers(address: SocketAddr, patience: Duration) -> bool {
        let ask = async {
            let mut connection = TcpStream::connect(address).await?;
            connection.write_all(REQUEST).await?;
            connection.read_u8().await
        };
        matches!(timeout(patience, ask).await, Ok(Ok(b'H')))
    }

    #[tokio::test]
    async fn a_request_that_comes_letter_by_letter_is_given_up() {
        let address = start("127.0.0.1").await;
        let (mut read, mut write) = TcpStream::connect(address).await.unwrap().into_split();
        let begun = Instant::now();
        tokio::spawn(async move {
            write.write_all(b"GET / HTTP/1.1\r\nX: ").await.unwrap();
            while write.write_all(b"x").await.is_ok() {
                sleep(Duration::from_millis(50)).await;
            }
        });
        let end = timeout(Duration::from_secs(5), read.read_u8()).await;
        assert!(end.expect("it is closed").is_err());
        assert!(begun.elapsed() >= Duration::from_millis(500));
    }

    #[tokio::test]
    async fn a_connection_that_is_used_stays_open() {
        let address = start("127.0.0.1").await;
        let mut connection = TcpStream::connect(address).await.unwrap();
        // Longer in all than the silence that would close it.
        for _ in 0..6 {
            connection.write_all(REQUEST).await.unwrap();
            let mut answer = [0; 512];
            assert!(connection.read(&mut answer).await.unwrap() > 0);
            sleep(Duration::from_millis(250)).await;
        }
    }

    #[tokio::test]
    async fn one_caller_has_a_share_and_gets_it_back() {
        let address = start("").await;
        let mut held = Vec::new();
        for _ in 0..5 {
            held.push(TcpStream::connect(address).await.unwrap());
        }
        sleep(Duration::from_millis(100)).await;
        assert!(!answers(address, Duration::from_millis(200)).await);
        drop(held);
        sleep(Duration::from_millis(100)).await;
        assert!(answers(address, Duration::from_millis(200)).await);
    }

    #[tokio::test]
    async fn a_proxy_of_ours_may_hold_more_than_one_share() {
        let address = start("127.0.0.1").await;
        let mut held = Vec::new();
        for _ in 0..10 {
            held.push(TcpStream::connect(address).await.unwrap());
        }
        assert!(answers(address, Duration::from_millis(200)).await);
    }

    #[tokio::test]
    async fn a_request_at_the_end_of_a_silence_still_gets_its_answer() {
        let address = start("127.0.0.1").await;
        let mut connection = TcpStream::connect(address).await.unwrap();
        for _ in 0..2 {
            sleep(Duration::from_millis(400)).await;
            connection
                .write_all(b"GET /slow HTTP/1.1\r\nHost: x\r\n\r\n")
                .await
                .unwrap();
            let mut answer = [0; 512];
            assert!(connection.read(&mut answer).await.unwrap() > 0);
        }
    }

    #[test]
    fn one_home_with_many_ipv6_addresses_has_one_share() {
        let callers = Callers::default();
        let mut held = Vec::new();
        for last in 0..5 {
            let address = format!("[2001:db8:1:2::{last}]:1000").parse().unwrap();
            held.extend(place(&callers, &Proxies::default(), 5, address));
        }
        assert_eq!(held.len(), 5);
        let sixth = "[2001:db8:1:2:ffff::1]:1000".parse().unwrap();
        assert!(place(&callers, &Proxies::default(), 5, sixth).is_none());
        let neighbour = "[2001:db8:1:3::1]:1000".parse().unwrap();
        assert!(place(&callers, &Proxies::default(), 5, neighbour).is_some());
    }
}
