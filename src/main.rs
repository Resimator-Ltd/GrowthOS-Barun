//! The Growth OS program: one binary with an `api` mode and a `worker` mode (D1).

mod worker;

use std::env;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::future::Future;
use std::io::{self, IsTerminal};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::ExitCode;
use std::sync::Arc;

use growthos_api::auth::mail::Smtp;
use growthos_api::{Prepared, Server, Settings};
use growthos_connect::vault::{self, Vault};
use growthos_domain::{Clock, WorkspaceId};
use growthos_runtime::example;
use growthos_store::Store;
use time::OffsetDateTime;
use tokio::net::TcpListener;
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::oneshot;
use tracing::info;

const ADDRESS: &str = "GROWTHOS_ADDRESS";
const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";
const DATABASE_URL: &str = "GROWTHOS_DATABASE_URL";
const PUBLIC_URL: &str = "GROWTHOS_PUBLIC_URL";
const OWNER_EMAIL: &str = "GROWTHOS_OWNER_EMAIL";
const PROXIES: &str = "GROWTHOS_TRUSTED_PROXIES";
const SMTP_URL: &str = "GROWTHOS_SMTP_URL";
const MAIL_FROM: &str = "GROWTHOS_MAIL_FROM";
const MASTER_KEY: &str = "GROWTHOS_MASTER_KEY_FILE";
const EXAMPLE: &str = "GROWTHOS_EXAMPLE_DATA";

const USAGE: &str = "Say which mode to start:
  growthos api      answers the browser
  growthos worker   runs jobs and agents
  growthos example FILE
                    adds example data to an empty database, never to the one of production
  growthos new-master-key FILE
                    makes the key that opens all stored keys, in a new file
  growthos change-master-key
                    puts a new master key in place of the one in use";

const KEEP_A_COPY: &str = "Keep a copy of the file, apart from the database and its backups: without it no stored key opens again";

enum Mode {
    Api,
    Worker,
    Example(PathBuf),
    NewMasterKey(PathBuf),
    ChangeMasterKey,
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
        Some("example") => match args.next() {
            Some(file) => Mode::Example(file.into()),
            None => return Err("The file with the example data is missing. ".to_owned()),
        },
        Some("new-master-key") => match args.next() {
            Some(file) => Mode::NewMasterKey(file.into()),
            None => return Err("The name of the new file is missing. ".to_owned()),
        },
        Some("change-master-key") => Mode::ChangeMasterKey,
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
    let mut stop = pin!(stop_signal()?);
    match mode {
        Mode::Api => {
            let address = address()?;
            let server = tokio::select! {
                server = server() => server?,
                // Asked to stop before it had started, for example while it waits for the database.
                () = &mut stop => return Ok(()),
            };
            let listener = TcpListener::bind(address)
                .await
                .map_err(|error| format!("cannot listen on {address}: {error}"))?;
            info!("api listening on {}", listener.local_addr()?);
            // The rest of the wait goes on in the server, which needs it for as long as it lives.
            let (stopping, stopped) = oneshot::channel::<()>();
            let mut serving = pin!(server.serve(listener, async {
                let _ = stopped.await;
            }));
            tokio::select! {
                result = &mut serving => result?,
                () = &mut stop => {
                    let _ = stopping.send(());
                    serving.await?;
                }
            }
        }
        Mode::Worker => {
            let (store, vault) = tokio::select! {
                ready = worker_store() => ready?,
                () = &mut stop => return Ok(()),
            };
            info!("worker started");
            worker::run(store, vault, Arc::new(SystemClock), stop).await?;
        }
        Mode::Example(file) => return add_example(file).await,
        Mode::NewMasterKey(file) => {
            vault::new_key_file(file)?;
            info!("the master key is written. {KEEP_A_COPY}");
            return Ok(());
        }
        Mode::ChangeMasterKey => {
            return tokio::select! {
                changed = change_master_key() => changed,
                () = &mut stop => Err(format!(
                    "the change of the master key was interrupted. `growthos change-master-key` finishes it. \
                     Until then keep the file that {MASTER_KEY} names, and the one beside it that ends in .new"
                )
                .into()),
            };
        }
    }
    info!("stopped");
    Ok(())
}

/// Fills an empty database with invented data, for this machine and for staging.
async fn add_example(file: &Path) -> Result<(), Box<dyn Error>> {
    // Whoever sets up production never sets this.
    if setting(EXAMPLE)? != "yes" {
        return Err(format!("{EXAMPLE} is not \"yes\"").into());
    }
    let example = fs::read_to_string(file)
        .map_err(|error| format!("cannot read {}: {error}", file.display()))?;
    // It has the same settings as the api, and makes the tables and the owner if need be.
    server().await?;
    let store = Store::connect(&setting(DATABASE_URL)?).await?;
    let mut work = store.begin(WorkspaceId::FIRST).await?;
    if example::add(&mut work, &example, SystemClock.now()).await? {
        work.commit().await?;
        info!("example data added");
    } else {
        info!("there is data already, so no example data was added");
    }
    Ok(())
}

/// Puts a new master key in place of the one in use. When it was interrupted, the next call finishes it.
async fn change_master_key() -> Result<(), Box<dyn Error>> {
    let file = PathBuf::from(setting(MASTER_KEY)?);
    let store = database(&setting(DATABASE_URL)?).await?;
    vault::change_key(&store, WorkspaceId::FIRST, &file)
        .await
        .map_err(|error| format!("{MASTER_KEY}: {error}"))?;
    info!(
        "the master key is changed. Start the api and the worker again. {KEEP_A_COPY}. \
         A backup of the database from before today needs the old one"
    );
    Ok(())
}

/// The vault, before anything else is done.
fn vault() -> Result<Vault, String> {
    Vault::from_file(Path::new(&setting(MASTER_KEY)?))
        .map_err(|error| format!("{MASTER_KEY}: {error}"))
}

/// Stops the start when the master key is not the one of this database.
async fn check(vault: &Vault, store: &Store) -> Result<(), String> {
    vault
        .check(store, WorkspaceId::FIRST)
        .await
        .map_err(|error| match error {
            vault::Error::WrongKey => format!(
                "{MASTER_KEY}: {error}. It needs the file that it was first started with, or the one after the \
                 last change. If a change was interrupted, `growthos change-master-key` finishes it"
            ),
            other => other.to_string(),
        })
}

async fn worker_store() -> Result<(Store, Vault), Box<dyn Error>> {
    let database_url = setting(DATABASE_URL)?;
    let vault = vault()?;
    let store = database(&database_url).await?;
    check(&vault, &store).await?;
    Ok((store, vault))
}

/// The database, brought up to date. The api and the worker may do this at the same time.
async fn database(url: &str) -> Result<Store, Box<dyn Error>> {
    let store = Store::connect(url).await?;
    store.migrate().await?;
    Ok(store)
}

/// The api, with the database brought up to date and the owner known.
async fn server() -> Result<Prepared, Box<dyn Error>> {
    // Everything is read first, so that one start names what is missing before anything is done.
    let database_url = setting(DATABASE_URL)?;
    let proxies = env::var(PROXIES).unwrap_or_default();
    let settings = Settings::new(&setting(PUBLIC_URL)?, &setting(OWNER_EMAIL)?, &proxies)
        .map_err(|error| format!("{error}. See {PUBLIC_URL}, {OWNER_EMAIL} and {PROXIES}"))?;
    let mailer = Smtp::new(&setting(SMTP_URL)?, &setting(MAIL_FROM)?)
        .map_err(|error| format!("{SMTP_URL} or {MAIL_FROM} makes no sense: {error}"))?;
    let connects = growthos_connect::providers::all()?;
    let vault = vault()?;
    let store = database(&database_url).await?;
    // Whether it is the right one is asked when there is a workspace for sure, before anything is served.
    let prepared = Server {
        models: Arc::new(worker::models(store.clone())),
        connects,
        vault,
        store: store.clone(),
        clock: Arc::new(SystemClock),
        mailer: Arc::new(mailer),
        settings,
    }
    .into_prepared()
    .await?;
    check(prepared.vault(), &store).await?;
    Ok(prepared)
}

/// A setting that has to be there. The message names it and never shows a value.
fn setting(name: &str) -> Result<String, String> {
    match env::var(name) {
        Ok(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(format!("{name} is not set")),
    }
}

struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }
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
