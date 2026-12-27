//! The Growth OS program: one binary with an `api` mode and a `worker` mode (D1).

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::future::Future;
use std::io::{self, IsTerminal};
use std::net::SocketAddr;
use std::process::ExitCode;

use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tracing::info;

const ADDRESS: &str = "GROWTHOS_ADDRESS";
const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

const USAGE: &str = "Say which mode to start:
  growthos api      answers the browser
  growthos worker   runs jobs and agents";

enum Mode {
    Api,
    Worker,
}

fn main() -> ExitCode {
    let mode = match mode(env::args_os().skip(1)) {
        Ok(mode) => mode,
        Err(problem) => {
            eprintln!("{problem}{USAGE}");
            return ExitCode::from(2);
        }
    };
    tracing_subscriber::fmt()
        .with_ansi(io::stdout().is_terminal())
        .init();
    match run(&mode) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Growth OS stopped: {error}");
            ExitCode::FAILURE
        }
    }
}

fn mode(mut args: impl Iterator<Item = OsString>) -> Result<Mode, String> {
    let Some(first) = args.next() else {
        return Err(String::new());
    };
    let mode = match first.to_str() {
        Some("api") => Mode::Api,
        Some("worker") => Mode::Worker,
        _ => return Err(format!("There is no mode {first:?}. ")),
    };
    match args.next() {
        None => Ok(mode),
        Some(extra) => Err(format!("{extra:?} is one argument too many. ")),
    }
}

#[tokio::main]
async fn run(mode: &Mode) -> Result<(), Box<dyn Error>> {
    // Listening for signals before anything else means none is missed during the start.
    let stop = stop_signal()?;
    match mode {
        Mode::Api => {
            let address = address()?;
            let listener = TcpListener::bind(address)
                .await
                .map_err(|error| format!("cannot listen on {address}: {error}"))?;
            info!("api listening on {}", listener.local_addr()?);
            growthos_api::serve(listener, stop).await?;
        }
        Mode::Worker => {
            info!("worker started");
            stop.await;
        }
    }
    info!("stopped");
    Ok(())
}

fn address() -> Result<SocketAddr, String> {
    let text = env::var(ADDRESS).unwrap_or_else(|_| DEFAULT_ADDRESS.to_owned());
    text.parse().map_err(|_| {
        format!("{ADDRESS} must be an address such as {DEFAULT_ADDRESS}, not {text:?}")
    })
}

/// Completes when the program is asked to stop, by Ctrl-C or by the host.
fn stop_signal() -> io::Result<impl Future<Output = ()> + Send + 'static> {
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut terminate = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = terminate.recv() => {}
        }
    })
}
