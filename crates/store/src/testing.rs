//! A fresh database for each test, copied from one that is already up to date, and a search for keys in what the
//! program says.
#![allow(clippy::expect_used, clippy::missing_panics_doc)]

use std::collections::HashSet;
use std::env;
use std::fmt;
use std::str::FromStr;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::postgres::{PgConnectOptions, PgConnection};
use sqlx::{AssertSqlSafe, ConnectOptions, Connection};
use uuid::{NoContext, Timestamp, Uuid};

use crate::{MIGRATIONS, Store, pool_options};

/// Names the Postgres to use. Without it: the one `just postgres` starts.
const URL: &str = "GROWTHOS_TEST_DATABASE_URL";
const DEFAULT_URL: &str = "postgres://growthos@127.0.0.1:24682/growthos";

/// Held while the database that the others are copied from is made.
const LOCK: i64 = 0x0067_726F_7774_686F;

/// Fails when a part of the key stands in what was said: four characters of it, or a few bytes more when it is written
/// as hex, as base64 or as a list of numbers. The message never shows it.
///
/// A key that is made of letters should have a sign in every four of them, or it is found where it is not.
pub fn holds_none_of(key: &[u8], said: &[u8], place: &str) {
    let hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    let numbers: Vec<String> = key.iter().map(u8::to_string).collect();
    let mut parts: HashSet<Vec<u8>> = HashSet::new();
    let mut look_for = |written: &[u8], length: usize| {
        parts.extend(written.windows(length).map(<[u8]>::to_vec));
    };
    // Random bytes can look like anything, so more of them are looked for.
    look_for(key, if key.is_ascii() { 4 } else { 6 });
    look_for(hex.as_bytes(), 10);
    look_for(hex.to_uppercase().as_bytes(), 10);
    // Wherever it begins in what was encoded.
    for start in 0..3 {
        let written = base64(&key[start..]);
        look_for(written.as_bytes(), 8);
        look_for(written.replace('+', "-").replace('/', "_").as_bytes(), 8);
    }
    for few in numbers.windows(4) {
        parts.insert(few.join(", ").into_bytes());
        parts.insert(few.join(",").into_bytes());
    }
    let lengths: HashSet<usize> = parts.iter().map(Vec::len).collect();
    for length in lengths {
        let found = said.windows(length).any(|one| parts.contains(one));
        assert!(!found, "a part of a key is in {place}");
    }
}

/// Without what fills it up at the end.
fn base64(bytes: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let whole = bytes.as_chunks::<3>().0;
    whole
        .iter()
        .flat_map(|&[a, b, c]| {
            let bits = u32::from_be_bytes([0, a, b, c]);
            [18, 12, 6, 0].map(|shift| char::from(SIGNS[(bits >> shift & 63) as usize]))
        })
        .collect()
}

/// A database for one test. It is removed when this value is dropped.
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
        let pool = pool_options()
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

    /// The address of this database, for a program that is started by the test.
    #[must_use]
    pub fn url(&self) -> String {
        self.server
            .clone()
            .database(&self.name)
            .to_url_lossy()
            .to_string()
    }

    /// The store of this database.
    #[must_use]
    pub fn store(&self) -> &Store {
        &self.store
    }
}

/// Without the server, whose settings hold a password (R-19).
impl fmt::Debug for TestDatabase {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TestDatabase")
            .field("name", &self.name)
            .finish_non_exhaustive()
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
    remove_abandoned(connection).await;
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

/// Removes the databases of tests that were stopped before they could do it. The name holds the
/// time it was made, so one that is less than an hour old is left alone.
async fn remove_abandoned(connection: &mut PgConnection) {
    let hour_ago = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("the clock is past 1970")
        .as_secs()
        - 60 * 60;
    let limit = Uuid::new_v7(Timestamp::from_unix(NoContext, hour_ago, 0));
    let abandoned: Vec<String> = sqlx::query_scalar(
        "select datname::text from pg_database
          where datname ~ '^growthos_test_[0-9a-f]{32}$' and datname < $1",
    )
    .bind(format!("growthos_test_{}", limit.simple()))
    .fetch_all(&mut *connection)
    .await
    .expect("the server lists its databases");
    for name in abandoned {
        let _ = sqlx::raw_sql(AssertSqlSafe(format!("drop database if exists {name}")))
            .execute(&mut *connection)
            .await;
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r19_a_key_is_found_in_every_way_of_writing_it() {
        const KEY: &[u8] = b"Q7~vX!2m~Z9!";
        holds_none_of(
            KEY,
            b"The key is not told, only that it begins with Q7~",
            "it",
        );
        assert_eq!(base64(b"Man"), "TWFu");
        for said in [
            "ends in ~Z9!",
            "[55, 126, 118, 88, 33]",
            "x:126,118,88,33",
            "37 7e765821326d",
            "7E765821326D",
            // `echo -n 'user:Q7~vX!2m~Z9!' | base64`
            "dXNlcjpRN352WCEybX5aOSE=",
        ] {
            let found = std::panic::catch_unwind(|| holds_none_of(KEY, said.as_bytes(), "it"));
            assert!(found.is_err(), "{said}");
        }
    }
}
