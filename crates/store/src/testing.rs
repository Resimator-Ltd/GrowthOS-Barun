//! A fresh database for each test, copied from one that is already up to date.
#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use std::env;
use std::str::FromStr;
use std::thread;

use sqlx::postgres::{PgConnectOptions, PgConnection, PgPoolOptions};
use sqlx::{AssertSqlSafe, ConnectOptions, Connection};
use uuid::Uuid;

use crate::{MIGRATIONS, Store};

/// Names the Postgres to use. Without it: the one `just postgres` starts.
const URL: &str = "GROWTHOS_TEST_DATABASE_URL";
const DEFAULT_URL: &str = "postgres://growthos@127.0.0.1:5432/growthos";

/// Held while the database that the others are copied from is made.
const LOCK: i64 = 0x0067_726F_7774_686F;

/// A database for one test. It is removed when this value is dropped.
#[derive(Debug)]
pub struct TestDatabase {
    name: String,
    server: PgConnectOptions,
    store: Store,
}

impl TestDatabase {
    /// Makes a database with every table and nothing in it.
    pub async fn new() -> Self {
        let url = env::var(URL).unwrap_or_else(|_| DEFAULT_URL.to_owned());
        let server = PgConnectOptions::from_str(&url)
            .expect("the address of the test database makes sense")
            .disable_statement_logging();
        let mut connection = connect(&server).await;
        let template = template(&server, &mut connection).await;
        let name = format!("growthos_test_{}", Uuid::now_v7().simple());
        run(
            &mut connection,
            format!("create database {name} template {template}"),
        )
        .await;
        let pool = PgPoolOptions::new()
            .max_connections(3)
            .connect_with(server.clone().database(&name))
            .await
            .expect("the new database answers");
        Self {
            name,
            server,
            store: Store { pool },
        }
    }

    /// The store of this database.
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let server = self.server.clone();
        let command = format!("drop database if exists {} with (force)", self.name);
        // A test may end inside its own runtime, which cannot wait, so another thread does.
        let removal = thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            if let Ok(runtime) = runtime {
                runtime.block_on(async {
                    if let Ok(mut connection) = PgConnection::connect_with(&server).await {
                        let _ = sqlx::raw_sql(AssertSqlSafe(command))
                            .execute(&mut connection)
                            .await;
                    }
                });
            }
        });
        let _ = removal.join();
    }
}

/// Makes the database to copy from, once for each version of the migrations, and names it.
async fn template(server: &PgConnectOptions, connection: &mut PgConnection) -> String {
    let version = MIGRATIONS
        .iter()
        .flat_map(|migration| migration.checksum.iter())
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
    let name = format!("growthos_template_{version:016x}");

    sqlx::query("select pg_advisory_lock($1)")
        .bind(LOCK)
        .execute(&mut *connection)
        .await
        .expect("the lock is given");
    let ready: bool =
        sqlx::query_scalar("select exists (select from pg_database where datname = $1)")
            .bind(&name)
            .fetch_one(&mut *connection)
            .await
            .expect("the server lists its databases");
    if !ready {
        // Made under another name first, so that one that was not finished is never copied.
        let draft = format!("{name}_draft");
        run(
            connection,
            format!("drop database if exists {draft} with (force)"),
        )
        .await;
        run(connection, format!("create database {draft}")).await;
        let mut inside = connect(&server.clone().database(&draft)).await;
        MIGRATIONS
            .run(&mut inside)
            .await
            .expect("the migrations run");
        inside.close().await.expect("the connection closes");
        remove_older(connection).await;
        run(
            connection,
            format!("alter database {draft} rename to {name}"),
        )
        .await;
    }
    sqlx::query("select pg_advisory_unlock($1)")
        .bind(LOCK)
        .execute(connection)
        .await
        .expect("the lock is returned");
    name
}

/// Removes the databases that older migrations were copied from. One that is in use stays.
async fn remove_older(connection: &mut PgConnection) {
    let older: Vec<String> = sqlx::query_scalar(
        "select datname::text from pg_database where datname ~ '^growthos_template_[0-9a-f]{16}$'",
    )
    .fetch_all(&mut *connection)
    .await
    .expect("the server lists its databases");
    for name in older {
        let _ = sqlx::raw_sql(AssertSqlSafe(format!("drop database if exists {name}")))
            .execute(&mut *connection)
            .await;
    }
}

async fn connect(options: &PgConnectOptions) -> PgConnection {
    PgConnection::connect_with(options)
        .await
        .expect("Postgres answers. `just postgres` starts it")
}

/// Runs a command whose text is made here, from names that are made here.
async fn run(connection: &mut PgConnection, command: String) {
    sqlx::raw_sql(AssertSqlSafe(command))
        .execute(connection)
        .await
        .expect("the server does as it is told");
}
