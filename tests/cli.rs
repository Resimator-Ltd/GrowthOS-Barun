//! The program from the outside: its arguments, its exit codes, and how it starts and stops.
#![allow(clippy::expect_used, clippy::panic)]

use std::fs::{self, Permissions};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use growthos_domain::WorkspaceId;
use growthos_gate::{self as gate, Answer};
use growthos_runtime::example;
use growthos_store::jobs;
use growthos_store::testing::TestDatabase;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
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
    /// Holds the master key.
    folder: PathBuf,
    database: TestDatabase,
    // The database works with this until the end of the test.
    runtime: Runtime,
}

impl Ready {
    fn new() -> Self {
        let runtime = Runtime::new().expect("a runtime");
        let folder = std::env::temp_dir().join(format!("growthos-cli-{}", Uuid::now_v7()));
        fs::create_dir(&folder).expect("a folder");
        assert!(new_master_key(&folder.join("master-key")).status.success());
        Self {
            folder,
            database: runtime.block_on(TestDatabase::new()),
            runtime,
        }
    }

    fn master_key(&self) -> PathBuf {
        self.folder.join("master-key")
    }

    fn change_master_key(&self) -> Output {
        let mut command = growthos();
        command
            .arg("change-master-key")
            .env("GROWTHOS_DATABASE_URL", self.database.url())
            .env("GROWTHOS_MASTER_KEY_FILE", self.master_key());
        command.output().expect("the program runs")
    }

    fn worker(&self) -> Command {
        let mut command = growthos();
        command
            .arg("worker")
            .env("GROWTHOS_MASTER_KEY_FILE", self.master_key())
            .env("GROWTHOS_DATABASE_URL", self.database.url());
        command
    }

    /// Lets nobody else in while `meanwhile` runs, as when the database is away.
    fn without_the_database(&self, meanwhile: impl FnOnce()) {
        let url = self.database.url();
        let name = url.rsplit('/').next().and_then(|end| end.split('?').next());
        let name = name.expect("the address ends with the name").to_owned();
        // From another database, because nobody can close the one they are in.
        let other = url.replace(&name, "postgres");
        self.runtime.block_on(async {
            // Not through the store, whose role may do none of this.
            let mut connection = PgConnection::connect(&other).await.expect("a database");
            let mut run = async |command: String| {
                sqlx::raw_sql(AssertSqlSafe(command))
                    .execute(&mut connection)
                    .await
                    .expect("the database obeys");
            };
            run(format!("alter database {name} allow_connections false")).await;
            run(format!(
                "select pg_terminate_backend(pid) from pg_stat_activity where datname = '{name}'"
            ))
            .await;
            meanwhile();
            run(format!("alter database {name} allow_connections true")).await;
        });
    }

    fn api(&self) -> Command {
        let mut command = growthos();
        command
            .arg("api")
            .env("GROWTHOS_MASTER_KEY_FILE", self.master_key())
            .env("GROWTHOS_DATABASE_URL", self.database.url())
            .env("GROWTHOS_PUBLIC_URL", "https://growthos.example")
            .env("GROWTHOS_OWNER_EMAIL", "owner@example.com")
            .env("GROWTHOS_TRUSTED_PROXIES", "127.0.0.1")
            .env("GROWTHOS_SMTP_URL", "smtp://127.0.0.1:1")
            .env("GROWTHOS_MAIL_FROM", "Growth OS <growthos@example.com>");
        command
    }
}

impl Drop for Ready {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn new_master_key(file: &Path) -> Output {
    let mut command = growthos();
    command.arg("new-master-key").arg(file);
    command.output().expect("the program runs")
}

/// Waits until the program connects.
fn asked(listener: &TcpListener) -> TcpStream {
    listener.set_nonblocking(true).expect("it can be asked");
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Ok((connection, _)) = listener.accept() {
            return connection;
        }
        assert!(Instant::now() < deadline, "it never asked the database");
        thread::sleep(Duration::from_millis(20));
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
    let ready = Ready::new();
    let mut command = ready.api();
    command.env("GROWTHOS_DATABASE_URL", format!("postgres://x@{address}/x"));
    let mut api = Running::start(command);
    let _connection = asked(&silent);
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
        "GROWTHOS_MASTER_KEY_FILE",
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
        // The key itself in place of the name of its file.
        ("GROWTHOS_MASTER_KEY_FILE", "canary-4711"),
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

/// Starts the api and the worker, which both have to stop, and gives what they say.
fn refused(ready: &Ready, file: &Path) -> String {
    let mut said = String::new();
    for mut command in [ready.api(), ready.worker()] {
        command.env("GROWTHOS_MASTER_KEY_FILE", file);
        // One that starts all the same would run for ever.
        let mut program = Running::start(command);
        assert_eq!(program.wait().code(), Some(1));
        let mut errors = String::new();
        let stderr = program.child.stderr.as_mut().expect("it is captured");
        stderr.read_to_string(&mut errors).expect("it is text");
        assert!(errors.contains("GROWTHOS_MASTER_KEY_FILE"), "{errors}");
        said += &errors;
        said.extend(program.lines.iter());
    }
    said
}

/// What was written after the mark, in parts of eight, so that a part of a key is found as well.
fn no_part_of(file: &Path, said: &str) {
    let written = fs::read_to_string(file).expect("the key");
    let key = written.trim_end().rsplit(':').next().expect("a key");
    assert_eq!(key.len(), 64);
    for part in key.as_bytes().windows(8) {
        let part = std::str::from_utf8(part).expect("digits");
        assert!(!said.contains(part));
    }
}

#[test]
fn r19_a_wrong_master_key_stops_the_start_and_is_not_shown() {
    let ready = Ready::new();
    let mut api = Running::start(ready.api());
    api.wait_for("api listening on");
    api.signal("TERM");
    assert_eq!(api.wait().code(), Some(0));

    let wrong = ready.folder.join("wrong");
    assert!(new_master_key(&wrong).status.success());
    let said = refused(&ready, &wrong);
    assert!(said.contains("this is not the master key of this database"));
    no_part_of(&wrong, &said);

    fs::set_permissions(&wrong, Permissions::from_mode(0o644)).expect("it is mine");
    let said = refused(&ready, &wrong);
    assert!(said.contains("others than its owner"), "{said}");
    no_part_of(&wrong, &said);

    let broken = ready.folder.join("broken");
    fs::write(&broken, "canary-4711").expect("a file");
    fs::set_permissions(&broken, Permissions::from_mode(0o600)).expect("it is mine");
    let said = refused(&ready, &broken);
    assert!(said.contains("holds no master key"), "{said}");
    assert!(!said.contains("canary-4711"), "{said}");
    refused(&ready, &ready.folder.join("nothing"));
}

#[test]
fn r19_a_master_key_is_made_once_and_changed_with_a_command() {
    let ready = Ready::new();
    let file = ready.master_key();
    let first = fs::read(&file).expect("the key");
    // It never replaces one.
    assert_eq!(new_master_key(&file).status.code(), Some(1));
    assert_eq!(fs::read(&file).expect("the key"), first);
    assert_eq!(run(&["new-master-key"]).status.code(), Some(2));

    let mut api = Running::start(ready.api());
    api.wait_for("api listening on");
    let old = ready.folder.join("old");
    fs::copy(&file, &old).expect("a copy");
    let output = ready.change_master_key();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let said = String::from_utf8_lossy(&output.stdout).into_owned();
    assert!(
        said.contains("Start the api and the worker again"),
        "{said}"
    );
    no_part_of(&old, &said);
    no_part_of(&file, &said);
    refused(&ready, &old);
    let mut worker = Running::start(ready.worker());
    worker.wait_for("worker started");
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

/// What the worker finds: the example data as it was two hours ago, and three answers since then.
struct Office {
    ready: Ready,
    /// Answered eleven minutes ago, so it can no longer be undone and is due.
    due: Uuid,
    /// Answered a moment ago.
    fresh: Uuid,
    /// Answered eleven minutes ago and taken back five minutes ago, so it is open.
    open: Uuid,
}

impl Office {
    fn new() -> Self {
        let ready = Ready::new();
        let store = ready.database.store();
        let now = OffsetDateTime::now_utc();
        let (due, fresh, open) = ready.runtime.block_on(async {
            let mut work = store.begin(WorkspaceId::FIRST).await.expect("a database");
            let owner = Uuid::now_v7();
            sqlx::query("insert into app.workspaces (id, name) values ($1, 'One')")
                .bind(Uuid::from(WorkspaceId::FIRST))
                .execute(work.connection())
                .await
                .expect("a workspace");
            sqlx::query(
                "insert into app.members (id, email, role) values ($1, 'o@example.com', 'owner')",
            )
            .bind(owner)
            .execute(work.connection())
            .await
            .expect("an owner");
            let file = include_str!("../seed/example.json");
            let before = now - time::Duration::hours(2);
            assert!(example::add(&mut work, file, before).await.expect("data"));
            let mut answered = Vec::new();
            for (question, minutes) in [
                ("Ask buyers for%", 11),
                ("Sign in to%", 1),
                ("Start with%", 11),
            ] {
                let id: Uuid =
                    sqlx::query_scalar("select id from app.questions where question like $1")
                        .bind(question)
                        .fetch_one(work.connection())
                        .await
                        .expect("the question");
                let yes = Answer::Yes { always: false };
                let at = now - time::Duration::minutes(minutes);
                gate::answer(&mut work, id.into(), owner.into(), yes, at)
                    .await
                    .expect("an answer that counts");
                answered.push(id);
            }
            let at = now - time::Duration::minutes(5);
            gate::undo(&mut work, answered[2].into(), owner.into(), at)
                .await
                .expect("it is taken back");
            work.commit().await.expect("it is saved");
            (answered[0], answered[1], answered[2])
        });
        Self {
            ready,
            due,
            fresh,
            open,
        }
    }

    fn worker(&self) -> Running {
        Running::start(self.ready.worker())
    }

    fn read(&self, query: &'static str, id: Uuid) -> String {
        let store = self.ready.database.store();
        self.ready.runtime.block_on(async {
            let mut work = store.begin(WorkspaceId::FIRST).await.expect("a database");
            sqlx::query_scalar(query)
                .bind(id)
                .fetch_one(work.connection())
                .await
                .expect("one answer")
        })
    }

    /// The action of a question.
    fn action(&self, question: Uuid) -> String {
        self.read(
            "select a.state from app.actions a join app.questions q on q.action_id = a.id
              where q.id = $1",
            question,
        )
    }

    /// How many jobs wait although their time has come.
    fn jobs_due(&self) -> String {
        self.read(
            "select count(*)::text from app.jobs
              where done_at is null and run_at <= now() and id <> $1",
            Uuid::nil(),
        )
    }

    /// How many questions ran out.
    fn expired(&self) -> String {
        self.read(
            "select count(*)::text from app.questions where state = 'expired' and id <> $1",
            Uuid::nil(),
        )
    }
}

fn eventually(what: &str, is_so: impl Fn() -> bool) {
    let deadline = Instant::now() + PATIENCE;
    while !is_so() {
        assert!(Instant::now() < deadline, "not in time: {what}");
        thread::sleep(Duration::from_millis(50));
    }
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

/// No service is connected yet, so what was approved is given up, and never called done.
#[test]
fn r04_the_worker_takes_up_what_is_due_and_nothing_else() {
    let office = Office::new();
    assert_eq!(office.action(office.due), "approved");
    let _worker = office.worker();
    eventually("the yes that is due", || {
        office.action(office.due) == "refused"
    });
    let why = office.read(
        "select l.detail->>'why' from app.audit_log l join app.questions q on q.action_id = l.action_id
          where q.id = $1 and l.event = 'given_up'",
        office.due,
    );
    assert_eq!(why, "no_service");
    // The yes of a moment ago can still be undone.
    assert_eq!(office.action(office.fresh), "approved");
    // The jobs of an hour are done by now, and the one that was taken back is still a question (R-08).
    eventually("the end of the queue", || office.jobs_due() == "0");
    assert_eq!(office.action(office.open), "waiting");
}

/// One job that fails does not hold up the others.
#[test]
fn the_worker_does_not_wait_after_a_job_that_fails() {
    let office = Office::new();
    let store = office.ready.database.store();
    office.ready.runtime.block_on(async {
        let mut work = store.begin(WorkspaceId::FIRST).await.expect("a database");
        for key in ["one", "two", "three"] {
            let long_ago = OffsetDateTime::UNIX_EPOCH;
            let nothing = Uuid::now_v7();
            jobs::add(&mut work, gate::RUN, key, nothing, long_ago)
                .await
                .expect("a job about nothing");
        }
        work.commit().await.expect("it is saved");
    });
    let mut worker = office.worker();
    worker.wait_for("worker started");
    // Three pauses would take longer than the patience of this test.
    eventually("the yes that is due", || {
        office.action(office.due) == "refused"
    });
}

#[test]
fn r07_the_worker_ends_a_question_whose_time_is_over() {
    let office = Office::new();
    assert_eq!(office.expired(), "0");
    let _worker = office.worker();
    // The ad budget had 1 hour and 45 minutes, and the other two have no deadline or a later one.
    eventually("the end of the question", || office.expired() == "1");
}

#[test]
fn the_worker_goes_on_after_the_database_was_away() {
    let ready = Ready::new();
    let mut worker = Running::start(ready.worker());
    worker.wait_for("worker started");
    ready.without_the_database(|| {
        worker.wait_for("the worker could not do its work");
    });
    worker.wait_for("the worker goes on");
    worker.signal("TERM");
    assert_eq!(worker.wait().code(), Some(0));
}

#[test]
fn worker_stops_while_it_waits_for_the_database() {
    let silent = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = silent.local_addr().expect("its address");
    let ready = Ready::new();
    let mut command = ready.worker();
    command.env("GROWTHOS_DATABASE_URL", format!("postgres://x@{address}/x"));
    let mut worker = Running::start(command);
    let _connection = asked(&silent);
    worker.signal("TERM");
    assert_eq!(worker.wait().code(), Some(0));
}

#[test]
fn a_worker_without_a_database_says_what_is_missing() {
    let output = run(&["worker"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("GROWTHOS_DATABASE_URL"));
}
