//! The api over a real connection, with a real database, a fake mail service and a clock that the
//! test moves.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used, dead_code)]

use std::future::{Future, pending};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use growthos_api::auth::mail::{Mail, MailError, Mailer};
use growthos_api::{Server, Settings};
use growthos_connect::models::Provider as AsksWithKey;
use growthos_connect::providers::mistral::Mistral;
use growthos_connect::providers::{Connects, Known, NotTaken};
use growthos_connect::vault::{Secret, Vault};
use growthos_domain::models::{
    Away, Model, Models, Offer, Price, Prompt, Provider, Reply, Silence,
};
use growthos_domain::{Clock, Currency, ModelId, Money, WorkspaceId};
use growthos_store::Store;
use growthos_store::testing::TestDatabase;
use serde_json::{Value, json};
use sqlx::Row;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use uuid::Uuid;

pub const OWNER: &str = "owner@example.com";
pub const STRANGER: &str = "stranger@example.com";

/// The models in the database. Nobody can ask one of them.
pub struct Offered(Store);

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

impl Models for Offered {
    fn all(&self) -> Later<'_, Result<Vec<Offer>, Away>> {
        Box::pin(async move {
            let mut work = self.0.begin(WorkspaceId::FIRST).await.map_err(|_| Away)?;
            let rows = sqlx::query(
                "select m.*, p.name as provider, p.limit_cents, p.limit_currency::text as limit_currency,
                        array(select o.id from app.models o where o.provider_id = p.id
                               and o.currency = p.limit_currency) as counted from app.models m join app.providers p on p.id = m.provider_id
                  order by p.name, m.name",
            )
            .fetch_all(work.connection())
            .await
            .map_err(|_| Away)?;
            let offers = rows.iter().map(|row| Offer {
                model: Model {
                    id: row.get::<Uuid, _>("id").into(),
                    provider: Provider {
                        id: row.get::<Uuid, _>("provider_id").into(),
                        name: row.get("provider"),
                        limit: row.get::<Option<i64>, _>("limit_cents").map(|cents| Money {
                            cents,
                            currency: Currency::parse(row.get("limit_currency")).unwrap(),
                        }),
                        counted: {
                            let counted: Vec<Uuid> = row.get("counted");
                            counted.into_iter().map(ModelId::from).collect()
                        },
                    },
                    hosted_in_eu: row.get("hosted_in_eu"),
                    allowed_for_personal_data: row.get("allowed_for_personal_data"),
                    price: Price {
                        input_cents: row.get("input_cents"),
                        output_cents: row.get("output_cents"),
                        currency: Currency::parse(row.get("currency")).unwrap(),
                    },
                },
                name: row.get("name"),
                writes: row.get::<&str, _>("kind") == "language",
            });
            Ok(offers.collect())
        })
    }

    fn about(&self, model: ModelId) -> Later<'_, Result<Option<Model>, Away>> {
        Box::pin(async move {
            let mut writing = self.all().await?.into_iter().filter(|one| one.writes);
            let found = writing.find(|one| one.model.id == model);
            Ok(found.map(|one| one.model))
        })
    }

    fn ask<'a>(&'a self, _: ModelId, _: Prompt<'a>) -> Later<'a, Result<Reply, Silence>> {
        Box::pin(async { panic!("the api asks no model") })
    }
}

pub struct TestClock(Mutex<OffsetDateTime>);

impl TestClock {
    pub fn pass(&self, time: Duration) {
        *self.0.lock().unwrap() += time;
    }
}

impl Clock for TestClock {
    fn now(&self) -> OffsetDateTime {
        *self.0.lock().unwrap()
    }
}

/// Keeps what it is given. It can be slow or broken, as a real one can.
#[derive(Default)]
pub struct Outbox {
    pub mails: Mutex<Vec<Mail>>,
    pub delay: std::time::Duration,
    pub broken: bool,
    pub panics_once: AtomicBool,
    pub fails_first: AtomicUsize,
}

impl Mailer for Outbox {
    fn send(&self, mail: Mail) -> Pin<Box<dyn Future<Output = Result<(), MailError>> + Send + '_>> {
        Box::pin(async move {
            tokio::time::sleep(self.delay).await;
            assert!(
                !self.panics_once.swap(false, Ordering::SeqCst),
                "a mail service that fails badly"
            );
            let left = &self.fails_first;
            let fails = left.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1));
            if self.broken || fails.is_ok() {
                return Err(MailError::NotReached);
            }
            self.mails.lock().unwrap().push(mail);
            Ok(())
        })
    }
}

/// A provider of models that takes a key or not, as the test says.
#[derive(Default)]
pub struct TestProvider {
    pub not_taken: Mutex<Option<NotTaken>>,
    pub tried: AtomicUsize,
}

impl AsksWithKey for TestProvider {
    fn ask<'a>(
        &'a self,
        _: &'a Secret,
        _: &'a str,
        _: Prompt<'a>,
    ) -> Later<'a, Result<Reply, Silence>> {
        panic!("the api asks no model")
    }
}

impl Connects for TestProvider {
    fn known(&self) -> Known {
        Mistral::new().unwrap().known()
    }

    fn try_key<'a>(&'a self, _: &'a Secret) -> Later<'a, Result<(), NotTaken>> {
        self.tried.fetch_add(1, Ordering::SeqCst);
        let says = self.not_taken.lock().unwrap().map_or(Ok(()), Err);
        Box::pin(async move { says })
    }
}

pub struct Answer {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Value,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        let found = self.headers.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.as_str())
    }

    /// What the browser would send back.
    pub fn cookie(&self) -> String {
        let set = self.header("set-cookie").expect("a cookie is set");
        set.split(';').next().unwrap().to_owned()
    }
}

pub struct Running {
    pub address: std::net::SocketAddr,
    pub clock: Arc<TestClock>,
    pub outbox: Arc<Outbox>,
    pub provider: Arc<TestProvider>,
    pub database: TestDatabase,
    stop: Mutex<Option<oneshot::Sender<()>>>,
    stopped: JoinHandle<()>,
}

impl Running {
    pub async fn new() -> Self {
        Self::with(Outbox::default()).await
    }

    pub async fn with(outbox: Outbox) -> Self {
        let database = TestDatabase::new().await;
        let clock = Arc::new(TestClock(Mutex::new(datetime!(2026-12-25 10:15 UTC))));
        let outbox = Arc::new(outbox);
        let (stop, asked) = oneshot::channel();
        let provider = Arc::new(TestProvider::default());
        let with = (&outbox, vec![provider.clone() as _]);
        let (address, stopped) = run(&database, &clock, with, OWNER, async {
            let _ = asked.await;
        })
        .await;
        Self {
            address,
            clock,
            outbox,
            provider,
            database,
            stop: Mutex::new(Some(stop)),
            stopped,
        }
    }

    /// Asks the program to stop, and waits until it did.
    pub async fn stop(&self) {
        self.stop
            .lock()
            .unwrap()
            .take()
            .expect("it runs")
            .send(())
            .unwrap();
        while !self.stopped.is_finished() {
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }

    pub async fn ask(&self, method: &str, path: &str, cookie: &str, body: &str) -> Answer {
        ask(self.address, method, path, cookie, body).await
    }

    /// Asks for a link through a proxy that adds this header.
    pub async fn ask_for_link_from(&self, email: &str, forwarded: &str) -> Answer {
        let body = json!({ "email": email }).to_string();
        let cookie = format!("a=b\r\nX-Forwarded-For: {forwarded}");
        self.ask("POST", "/api/v1/auth/link", &cookie, &body).await
    }

    pub async fn ask_for_link(&self, email: &str) -> Answer {
        let body = json!({ "email": email }).to_string();
        self.ask("POST", "/api/v1/auth/link", "", &body).await
    }

    /// Waits until `count` mails were sent, and gives the last one.
    pub async fn mail(&self, count: usize) -> Mail {
        for _ in 0..200 {
            let mails = self.outbox.mails.lock().unwrap().clone();
            if mails.len() >= count {
                return mails[count - 1].clone();
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("mail number {count} never came");
    }

    pub async fn token(&self, count: usize) -> String {
        self.ask_for_link(OWNER).await;
        token_in(&self.mail(count).await)
    }

    pub async fn open(&self, token: &str) -> Answer {
        let body = json!({ "token": token }).to_string();
        self.ask("POST", "/api/v1/auth/session", "", &body).await
    }

    pub async fn sign_in(&self) -> String {
        let answer = self.open(&self.token(1).await).await;
        assert_eq!(answer.status, 204, "{}", answer.body);
        answer.cookie()
    }

    pub async fn settings(&self, cookie: &str) -> Answer {
        self.ask("GET", "/api/v1/settings", cookie, "").await
    }
}

/// The tests connect from this machine, so it is the proxy, and a test can say who is behind it.
fn settings(owner: &str) -> Settings {
    Settings::new("https://growthos.example/", owner, "127.0.0.1").unwrap()
}

/// Starts another program on the same database.
pub async fn start(
    database: &TestDatabase,
    clock: &Arc<TestClock>,
    outbox: &Arc<Outbox>,
    owner: &str,
) -> std::net::SocketAddr {
    let with = (outbox, Vec::new());
    run(database, clock, with, owner, pending()).await.0
}

async fn run(
    database: &TestDatabase,
    clock: &Arc<TestClock>,
    (outbox, connects): (&Arc<Outbox>, Vec<Arc<dyn Connects>>),
    owner: &str,
    stop: impl Future<Output = ()> + Send + 'static,
) -> (std::net::SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = Server {
        store: database.store().clone(),
        clock: clock.clone(),
        mailer: outbox.clone(),
        models: Arc::new(Offered(database.store().clone())),
        connects,
        vault: Vault::for_test().unwrap(),
        settings: settings(owner),
    };
    let server = server.into_prepared().await.expect("the owner is known");
    let running = tokio::spawn(async move { server.serve(listener, stop).await.unwrap() });
    (address, running)
}

/// A program that was not started yet.
pub fn server(database: &TestDatabase, owner: &str) -> Server {
    Server {
        store: database.store().clone(),
        clock: Arc::new(TestClock(Mutex::new(datetime!(2026-12-25 10:15 UTC)))),
        mailer: Arc::new(Outbox::default()),
        models: Arc::new(Offered(database.store().clone())),
        connects: Vec::new(),
        vault: Vault::for_test().unwrap(),
        settings: settings(owner),
    }
}

pub async fn ask(
    address: std::net::SocketAddr,
    method: &str,
    path: &str,
    cookie: &str,
    body: &str,
) -> Answer {
    let mut connection = TcpStream::connect(address).await.unwrap();
    let kind = if body.is_empty() {
        ""
    } else {
        "Content-Type: application/json\r\n"
    };
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: test\r\nConnection: close\r\nCookie: {cookie}\r\n{kind}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    connection.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    connection.read_to_string(&mut answer).await.unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").expect("a head and a body");
    let mut lines = head.lines();
    let status = lines.next().unwrap().split(' ').nth(1).unwrap();
    Answer {
        status: status.parse().unwrap(),
        headers: lines
            .filter_map(|line| line.split_once(": "))
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        body: serde_json::from_str(body).unwrap_or(Value::Null),
    }
}

/// An open stream of events, as a browser holds it.
pub struct Stream {
    pub head: String,
    connection: TcpStream,
    heard: String,
}

impl Stream {
    pub async fn open(address: std::net::SocketAddr, cookie: &str) -> Self {
        let mut connection = TcpStream::connect(address).await.unwrap();
        let request = format!(
            "GET /api/v1/events HTTP/1.1\r\nHost: test\r\nConnection: close\r\nCookie: {cookie}\r\n\r\n"
        );
        connection.write_all(request.as_bytes()).await.unwrap();
        let mut stream = Self {
            head: String::new(),
            connection,
            heard: String::new(),
        };
        stream.head = stream.until("\r\n\r\n").await.expect("a head");
        stream
    }

    /// Everything up to the first `end`, or nothing when the stream is over before it.
    pub async fn until(&mut self, end: &str) -> Option<String> {
        let patience = std::time::Duration::from_secs(12);
        tokio::time::timeout(patience, self.read_until(end))
            .await
            .expect("it is said in time")
    }

    async fn read_until(&mut self, end: &str) -> Option<String> {
        loop {
            if let Some(at) = self.heard.find(end) {
                let rest = self.heard.split_off(at + end.len());
                return Some(std::mem::replace(&mut self.heard, rest));
            }
            let mut bytes = [0; 4096];
            let count = self.connection.read(&mut bytes).await.unwrap_or(0);
            if count == 0 {
                return None;
            }
            self.heard
                .push_str(std::str::from_utf8(&bytes[..count]).unwrap());
        }
    }

    /// The next event, with its name and what it carries. Nothing when the stream is over.
    pub async fn event(&mut self) -> Option<(String, Value)> {
        self.until("event: ").await?;
        let name = self.until("\n").await?.trim().to_owned();
        self.until("data: ").await?;
        let data = self.until("\n").await?;
        Some((name, serde_json::from_str(&data).unwrap()))
    }

    /// Whether it is over, without an event before that.
    pub async fn is_over(&mut self) -> bool {
        self.event().await.is_none()
    }
}

pub fn token_in(mail: &Mail) -> String {
    let link = mail.text.lines().find(|line| line.starts_with("https://"));
    let (address, token) = link.expect("a link").split_once('#').expect("a token");
    assert_eq!(address, "https://growthos.example/sign-in");
    token.to_owned()
}
