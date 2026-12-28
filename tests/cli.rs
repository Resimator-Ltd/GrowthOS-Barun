//! The program from the outside: its arguments, its exit codes, and how it starts and stops.
#![allow(clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use growthos_domain::WorkspaceId;
use growthos_gate::{self as gate, Answer, Became, State};
use growthos_runtime::example;
use growthos_store::testing::TestDatabase;
use time::OffsetDateTime;
use tokio::runtime::Runtime;
use uuid::Uuid;

const PATIENCE: Duration = Duration::from_secs(10);

fn growthos() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_growthos"));
    command.env_clear();
    // Port 0 lets the system pick a free one, so tests can run side by side.
    command.env("GROWTHOS_ADDRESS", "127.0.0.1:0");
    command
}

/// The program with everything the api needs, and a database of its own.
struct Ready {
    database: TestDatabase,
    // The database works with this until the end of the test.
    runtime: Runtime,
}

impl Ready {
    fn new() -> Self {
        let runtime = Runtime::new().expect("a runtime");
        Self {
            database: runtime.block_on(TestDatabase::new()),
            runtime,
        }
    }

    fn api(&self) -> Command {
        let mut command = growthos();
        command
            .arg("api")
            .env("GROWTHOS_DATABASE_URL", self.database.url())
            .env("GROWTHOS_PUBLIC_URL", "https://growthos.example")
            .env("GROWTHOS_OWNER_EMAIL", "owner@example.com")
            .env("GROWTHOS_TRUSTED_PROXIES", "127.0.0.1")
            .env("GROWTHOS_SMTP_URL", "smtp://127.0.0.1:1")
            .env("GROWTHOS_MAIL_FROM", "Growth OS <growthos@example.com>");
        command
    }
}

impl Ready {
    /// It needs nothing but the database.
    fn worker(&self) -> Command {
        let mut command = growthos();
        command
            .arg("worker")
            .env("GROWTHOS_DATABASE_URL", self.database.url());
        command
    }

    /// How many jobs are due and not done.
    fn waiting_jobs(&self, now: OffsetDateTime) -> i64 {
        self.runtime.block_on(async {
            let store = self.database.store();
            let mut work = store.begin(WorkspaceId::FIRST).await.expect("a start");
            sqlx::query_scalar(
                "select count(*) from app.jobs where done_at is null and run_at <= $1",
            )
            .bind(now)
            .fetch_one(work.connection())
            .await
            .expect("a number")
        })
    }
}

fn run(args: &[&str]) -> Output {
    growthos().args(args).output().expect("the program runs")
}

/// A running program, killed if a test fails before it stops.
struct Running {
    child: Child,
    lines: mpsc::Receiver<String>,
}

impl Running {
    fn start(mut command: Command) -> Self {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the program starts");
        let output = child.stdout.take().expect("its output is captured");
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self { child, lines }
    }

    /// Waits for a line that contains `text` and returns what follows it.
    fn wait_for(&mut self, text: &str) -> String {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    if let Some((_, rest)) = line.split_once(text) {
                        return rest.trim().to_owned();
                    }
                }
                Err(_) => {
                    let _ = self.child.kill();
                    let mut errors = String::new();
                    if let Some(mut stderr) = self.child.stderr.take() {
                        let _ = stderr.read_to_string(&mut errors);
                    }
                    panic!("the program never said {text:?}. Its errors: {errors}");
                }
            }
        }
    }

    fn signal(&self, name: &str) {
        let status = Command::new("kill")
            .args(["-s", name, &self.child.id().to_string()])
            .status()
            .expect("kill runs");
        assert!(status.success());
    }

    fn wait(&mut self) -> ExitStatus {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(status) = self
                .child
                .try_wait()
                .expect("the program can be waited for")
            {
                return status;
            }
            assert!(Instant::now() < deadline, "the program did not stop");
            thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn without_a_mode_it_explains_itself_and_fails() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(2));
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("growthos api"), "{message}");
    assert!(message.contains("growthos worker"), "{message}");
}

#[test]
fn an_unknown_mode_is_named_and_refused() {
    let output = run(&["apii"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("apii"));
}

#[test]
fn an_extra_argument_is_refused() {
    assert_eq!(run(&["api", "worker"]).status.code(), Some(2));
}

#[test]
fn an_address_that_makes_no_sense_stops_the_start() {
    let output = Ready::new()
        .api()
        .env("GROWTHOS_ADDRESS", "somewhere")
        .output()
        .expect("the program runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("GROWTHOS_ADDRESS"));
}

#[test]
fn api_accepts_connections_and_stops_cleanly() {
    let ready = Ready::new();
    for signal in ["TERM", "INT"] {
        let mut api = Running::start(ready.api());
        let address = api.wait_for("api listening on");
        TcpStream::connect(&address).expect("it accepts a connection");
        api.signal(signal);
        assert_eq!(api.wait().code(), Some(0), "after {signal}");
        assert!(TcpStream::connect(&address).is_err(), "it still listens");
    }
}

#[test]
fn a_request_that_never_ends_does_not_keep_the_api_running() {
    let ready = Ready::new();
    let mut api = Running::start(ready.api());
    let address = api.wait_for("api listening on");
    let mut slow = TcpStream::connect(&address).expect("it accepts a connection");
    slow.write_all(b"GET / HTTP/1.1\r\n")
        .expect("the request starts");
    // Another request is answered, so the server has seen the slow one as well.
    let mut other = TcpStream::connect(&address).expect("it accepts a second connection");
    other
        .write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
        .expect("the second request is sent");
    let mut answer = String::new();
    other
        .read_to_string(&mut answer)
        .expect("it is answered in full");
    assert!(answer.starts_with("HTTP/1.1 404"), "{answer}");

    api.signal("TERM");
    assert_eq!(api.wait().code(), Some(0));
}

/// A host that asks a program to stop while it still waits for its database gets it at once.
#[test]
fn api_stops_while_it_waits_for_the_database() {
    let silent = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = silent.local_addr().expect("its address");
    let mut command = Ready::new().api();
    command.env("GROWTHOS_DATABASE_URL", format!("postgres://x@{address}/x"));
    let mut api = Running::start(command);
    let _connection = silent.accept().expect("it asks the database");
    let start = Instant::now();
    api.signal("TERM");
    assert_eq!(api.wait().code(), Some(0));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_missing_setting_is_named() {
    let ready = Ready::new();
    for name in [
        "GROWTHOS_DATABASE_URL",
        "GROWTHOS_PUBLIC_URL",
        "GROWTHOS_OWNER_EMAIL",
        "GROWTHOS_TRUSTED_PROXIES",
        "GROWTHOS_SMTP_URL",
        "GROWTHOS_MAIL_FROM",
    ] {
        for value in [None, Some("")] {
            let mut command = ready.api();
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
            let output = command.output().expect("the program runs");
            assert_eq!(output.status.code(), Some(1), "{name}");
            let message = String::from_utf8_lossy(&output.stderr);
            assert!(message.contains(name), "{message}");
        }
    }
}

#[test]
fn r19_a_setting_that_makes_no_sense_is_not_repeated() {
    let ready = Ready::new();
    for (name, value) in [
        ("GROWTHOS_SMTP_URL", "nothing://name:canary-4711@host"),
        (
            "GROWTHOS_DATABASE_URL",
            "nothing://name:canary-4711@host/db",
        ),
        (
            "GROWTHOS_DATABASE_URL",
            "postgres://name:canary-4711@127.0.0.1:24682/none",
        ),
        ("GROWTHOS_PUBLIC_URL", "canary-4711"),
        (
            "GROWTHOS_PUBLIC_URL",
            "https://growthos.example/#canary-4711",
        ),
        ("GROWTHOS_OWNER_EMAIL", "canary-4711"),
        ("GROWTHOS_TRUSTED_PROXIES", "canary-4711"),
    ] {
        let output = ready
            .api()
            .env(name, value)
            .output()
            .expect("the program runs");
        assert_eq!(output.status.code(), Some(1), "{name}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("Growth OS stopped"));
        for text in [output.stdout, output.stderr] {
            let text = String::from_utf8_lossy(&text).into_owned();
            assert!(!text.contains("canary-4711"), "{text}");
        }
    }
}

/// Only where it is allowed, and only once.
#[test]
fn example_data_is_added_only_where_it_is_allowed() {
    let ready = Ready::new();
    let example = |allowed: Option<&str>, file: &str| {
        let mut command = ready.api();
        command.env("GROWTHOS_EXAMPLE_DATA", allowed.unwrap_or_default());
        let mut again = growthos();
        again.args(["example", file]);
        for (name, value) in command.get_envs() {
            again.env(name, value.unwrap_or_default());
        }
        again.output().expect("the program runs")
    };
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/seed/example.json");
    for refused in [None, Some("no")] {
        let output = example(refused, file);
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("GROWTHOS_EXAMPLE_DATA"));
    }
    assert_eq!(example(Some("yes"), "nothing.json").status.code(), Some(1));
    // The refused ones above added nothing, or this would find data already.
    for said in ["example data added", "no example data was added"] {
        let output = example(Some("yes"), file);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains(said));
    }
    assert_eq!(run(&["example"]).status.code(), Some(2));
}

#[test]
fn an_address_in_use_is_named() {
    let taken = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = taken.local_addr().expect("its address").to_string();
    let output = Ready::new()
        .api()
        .env("GROWTHOS_ADDRESS", &address)
        .output()
        .expect("the program runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains(&address));
}

#[test]
fn worker_starts_and_stops_cleanly() {
    let ready = Ready::new();
    for signal in ["TERM", "INT"] {
        let mut worker = Running::start(ready.worker());
        worker.wait_for("worker started");
        worker.signal(signal);
        assert_eq!(worker.wait().code(), Some(0), "after {signal}");
    }
}

#[test]
fn worker_stops_while_it_waits_for_the_database() {
    let silent = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = silent.local_addr().expect("its address");
    let mut command = Ready::new().worker();
    command.env("GROWTHOS_DATABASE_URL", format!("postgres://x@{address}/x"));
    let mut worker = Running::start(command);
    let _connection = silent.accept().expect("it asks the database");
    let start = Instant::now();
    worker.signal("TERM");
    assert_eq!(worker.wait().code(), Some(0));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn worker_names_the_setting_that_is_missing() {
    let output = growthos().arg("worker").output().expect("the program runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("GROWTHOS_DATABASE_URL"));
}

/// The words of a yes are there before anything is done. So somebody has to do it, or say that it did
/// not happen.
#[test]
fn worker_carries_out_what_is_due() {
    let ready = Ready::new();
    // The api makes the workspace and its owner.
    let mut api = Running::start(ready.api());
    api.wait_for("api listening on");
    api.signal("TERM");
    api.wait();

    // It has nothing to do yet, so it has to look again later.
    let mut worker = Running::start(ready.worker());
    worker.wait_for("worker started");
    thread::sleep(Duration::from_millis(300));

    // Two questions of three hours ago. The time of the first ran out, and the owner said yes to the
    // second an hour ago.
    let now = OffsetDateTime::now_utc();
    let asked = now - time::Duration::hours(3);
    let answered = now - time::Duration::hours(1);
    let (budget, price) = ready.runtime.block_on(async {
        let store = ready.database.store();
        let mut work = store.begin(WorkspaceId::FIRST).await.expect("a start");
        let file = include_str!("../seed/example.json");
        assert!(example::add(&mut work, file, asked).await.expect("data"));
        let all = gate::inbox(&mut work, asked, answered)
            .await
            .expect("an inbox");
        let find = |words: &str| {
            let found = all.iter().find(|one| one.question.contains(words));
            found.expect("the question").id
        };
        let owner: Uuid = sqlx::query_scalar("select id from app.members")
            .fetch_one(work.connection())
            .await
            .expect("the owner");
        let yes = Answer::Yes { always: false };
        let price = find("€190");
        gate::answer(&mut work, price, owner.into(), yes, answered)
            .await
            .expect("an answer");
        work.commit().await.expect("it is saved");
        (find("ad budget"), price)
    });
    let state = |question| {
        ready.runtime.block_on(async {
            let store = ready.database.store();
            let mut work = store.begin(WorkspaceId::FIRST).await.expect("a start");
            let found = gate::question(&mut work, question, now).await;
            found.expect("an answer").expect("the question").0.state
        })
    };
    let given_up = |state: &State| matches!(state, State::Answered(answer) if answer.became == Became::GivenUp);
    let deadline = Instant::now() + PATIENCE;
    while !given_up(&state(price)) || ready.waiting_jobs(now) > 0 {
        assert!(Instant::now() < deadline, "{:?}", state(price));
        thread::sleep(Duration::from_millis(50));
    }
    assert!(matches!(state(budget), State::Expired(_)));
    worker.signal("TERM");
    assert_eq!(worker.wait().code(), Some(0));
}
