//! The program from the outside: its arguments, its exit codes, and how it starts and stops.
#![allow(clippy::expect_used, clippy::panic)]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(10);

fn growthos() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_growthos"));
    // Port 0 lets the system pick a free one, so tests can run side by side.
    command.env("GROWTHOS_ADDRESS", "127.0.0.1:0");
    command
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
    fn start(mode: &str) -> Self {
        let mut child = growthos()
            .arg(mode)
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
    let output = growthos()
        .arg("api")
        .env("GROWTHOS_ADDRESS", "somewhere")
        .output()
        .expect("the program runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains("GROWTHOS_ADDRESS"));
}

#[test]
fn api_accepts_connections_and_stops_cleanly() {
    for signal in ["TERM", "INT"] {
        let mut api = Running::start("api");
        let address = api.wait_for("api listening on");
        TcpStream::connect(&address).expect("it accepts a connection");
        api.signal(signal);
        assert_eq!(api.wait().code(), Some(0), "after {signal}");
        assert!(TcpStream::connect(&address).is_err(), "it still listens");
    }
}

#[test]
fn a_request_that_never_ends_does_not_keep_the_api_running() {
    let mut api = Running::start("api");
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

#[test]
fn an_address_in_use_is_named() {
    let taken = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let address = taken.local_addr().expect("its address").to_string();
    let output = growthos()
        .arg("api")
        .env("GROWTHOS_ADDRESS", &address)
        .output()
        .expect("the program runs");
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stderr).contains(&address));
}

#[test]
fn worker_starts_and_stops_cleanly() {
    for signal in ["TERM", "INT"] {
        let mut worker = Running::start("worker");
        worker.wait_for("worker started");
        worker.signal(signal);
        assert_eq!(worker.wait().code(), Some(0), "after {signal}");
    }
}
