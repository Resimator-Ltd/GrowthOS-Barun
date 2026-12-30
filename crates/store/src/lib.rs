//! The connection pool, migrations, the job queue and the live events.

pub mod events;
pub mod jobs;
#[cfg(feature = "testing")]
pub mod testing;

use std::net::IpAddr;
use std::str::FromStr;
use std::time::Duration;

use growthos_domain::WorkspaceId;
use sqlx::ConnectOptions;
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::postgres::{PgConnectOptions, PgConnection, PgPool, PgPoolOptions, PgSslMode};
use uuid::Uuid;

/// How long to wait for a connection. Shorter than the usual 30 seconds, so that someone who waits
/// soon hears that it failed.
const PATIENCE: Duration = Duration::from_secs(5);

static MIGRATIONS: Migrator = sqlx::migrate!("../../migrations");

/// What can go wrong between the program and its database.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A query or the connection failed.
    #[error("the database refused or could not be reached: {0}")]
    Database(#[from] sqlx::Error),
    /// The database is on another machine, and the way there would not be safe.
    #[error("a database on another machine needs sslmode=verify-full in its address")]
    Unprotected,
    /// The tables could not be brought up to date.
    #[error("the database could not be brought up to date: {0}")]
    Migration(#[from] MigrateError),
    /// A query had ended the transaction by itself, so the commit had nothing left to save.
    #[error("the work was over before it was committed")]
    AlreadyOver,
}

/// The database. The only way to its tables is [`Store::begin`], for one workspace at a time.
#[derive(Clone, Debug)]
pub struct Store {
    pool: PgPool,
}

impl Store {
    /// Connects to the Postgres at `url`. One on another machine needs `sslmode=verify-full`: the way
    /// there is encrypted, and the certificate has to name that machine. `sslrootcert` names the file
    /// with the host's own authority, when it has one.
    ///
    /// # Errors
    ///
    /// Returns an error if `url` makes no sense, would send the password and the data unprotected, or
    /// if the database cannot be reached.
    pub async fn connect(url: &str) -> Result<Self, Error> {
        let options = PgConnectOptions::from_str(url)?;
        if !is_safe(&options) {
            return Err(Error::Unprotected);
        }
        let pool = pool_options().connect_with(options).await?;
        Ok(Self { pool })
    }

    /// Brings the tables up to date. Doing it again changes nothing.
    ///
    /// # Errors
    ///
    /// Returns an error if a migration fails, or if one that already ran has changed since.
    pub async fn migrate(&self) -> Result<(), Error> {
        Ok(MIGRATIONS.run(&self.pool).await?)
    }

    /// Makes a new, empty workspace.
    ///
    /// # Errors
    ///
    /// Returns an error if the database refuses, for example because `name` is empty.
    pub async fn create_workspace(&self, name: &str) -> Result<WorkspaceId, Error> {
        let workspace = WorkspaceId::from(Uuid::now_v7());
        let mut work = self.begin(workspace).await?;
        sqlx::query("insert into app.workspaces (id, name) values ($1, $2)")
            .bind(Uuid::from(workspace))
            .bind(name)
            .execute(work.connection())
            .await?;
        work.commit().await?;
        Ok(workspace)
    }

    /// Starts work in one workspace. Nothing in another one can be read or changed by it, because
    /// Postgres checks every row (D13).
    ///
    /// # Errors
    ///
    /// Returns an error if the database cannot be reached.
    pub async fn begin(&self, workspace: WorkspaceId) -> Result<Work, Error> {
        let mut transaction = self.pool.begin().await?;
        // Both last until the transaction ends, so nothing is left on the connection.
        sqlx::query("set local role growthos_app")
            .execute(&mut *transaction)
            .await?;
        sqlx::query("select set_config('app.workspace_id', $1, true)")
            .bind(Uuid::from(workspace).to_string())
            .execute(&mut *transaction)
            .await?;
        Ok(Work {
            transaction,
            workspace,
        })
    }
}

/// Whether nobody on the way can read what is said, or pretend to be the database.
fn is_safe(options: &PgConnectOptions) -> bool {
    let host = options.get_host();
    if matches!(options.get_ssl_mode(), PgSslMode::VerifyFull)
        || options.get_socket().is_some()
        // A host that begins like this is the folder of a socket, too.
        || host.starts_with('/')
    {
        return true;
    }
    let is_here = |address: &str| {
        let address = address.trim_matches(['[', ']']);
        address.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    };
    if !host.eq_ignore_ascii_case("localhost") && !is_here(host) {
        return false;
    }
    // An address given as `hostaddr` is called in place of the host. The options tell it only as part
    // of a whole address, which cannot be made from every name, so these are replaced by plain ones.
    let plain = options.clone().username("name").host("localhost");
    plain
        .to_url_lossy()
        .query_pairs()
        .all(|(name, address)| name != "hostaddr" || is_here(&address))
}

/// The settings of every pool. A few things outlive a transaction in Postgres, such as a temporary
/// table, so they are cleared before the connection serves another workspace.
fn pool_options() -> PgPoolOptions {
    PgPoolOptions::new()
        .acquire_timeout(PATIENCE)
        .after_release(|connection, _| {
            Box::pin(async move {
                sqlx::raw_sql(
                    "close all; discard temp; unlisten *; reset role; reset all;
                 select pg_advisory_unlock_all()",
                )
                .execute(connection)
                .await?;
                Ok(true)
            })
        })
}

/// A transaction in one workspace. Unless it is committed, it leaves no trace.
#[derive(Debug)]
pub struct Work {
    transaction: sqlx::Transaction<'static, sqlx::Postgres>,
    workspace: WorkspaceId,
}

impl Work {
    /// The connection to run queries on. A module uses it for its own tables only, and never ends
    /// the transaction through it.
    pub fn connection(&mut self) -> &mut PgConnection {
        &mut self.transaction
    }

    /// Whose work it is.
    #[must_use]
    pub const fn workspace(&self) -> WorkspaceId {
        self.workspace
    }

    /// Saves everything done in this transaction.
    ///
    /// # Errors
    ///
    /// Returns an error if the database could not save it, or if an earlier query in this
    /// transaction failed. Then nothing was saved. It is also an error if a query ended the
    /// transaction by itself, which none should.
    pub async fn commit(mut self) -> Result<(), Error> {
        // After a failed query Postgres answers a commit by undoing everything, and does not call
        // that an error. Any query before it does fail, so one is asked first.
        let still_open: bool = sqlx::query_scalar(
            "select current_user = 'growthos_app'
                    and current_setting('app.workspace_id', true) is not distinct from $1",
        )
        .bind(Uuid::from(self.workspace).to_string())
        .fetch_one(&mut *self.transaction)
        .await?;
        if !still_open {
            return Err(Error::AlreadyOver);
        }
        Ok(self.transaction.commit().await?)
    }
}

#[cfg(all(test, feature = "testing"))]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// Through the public functions this cannot be seen, because each piece of work sets both again.
    #[tokio::test]
    async fn d7_nothing_is_left_on_a_connection_after_the_work() {
        let database = testing::TestDatabase::new().await;
        let pool = &database.store().pool;
        // One connection for everything, so that what is left on it must show.
        let mut only = pool.acquire().await.unwrap();
        let before: String = sqlx::query_scalar("select current_user::text")
            .fetch_one(&mut *only)
            .await
            .unwrap();
        drop(only);
        for _ in 0..pool.options().get_max_connections() {
            database.store().create_workspace("One").await.unwrap();
        }
        let mut held = Vec::new();
        for _ in 0..pool.size() {
            let mut connection = pool.acquire().await.unwrap();
            let left: (String, Option<String>) = sqlx::query_as(
                "select current_user::text, nullif(current_setting('app.workspace_id', true), '')",
            )
            .fetch_one(&mut *connection)
            .await
            .unwrap();
            assert_eq!(left, (before.clone(), None));
            held.push(connection);
        }
    }

    /// What `PGHOST` can say, which no address can.
    #[test]
    fn a_host_from_the_environment_follows_the_same_rule() {
        let from = |host: &str| PgConnectOptions::new_without_pgpass().host(host);
        for here in [
            "/var/run/postgresql",
            "::1",
            "[::1]",
            "127.0.0.1",
            "localhost",
        ] {
            assert!(is_safe(&from(here)), "{here}");
        }
        for elsewhere in ["", "db.example", "2001:db8::7", "127.0.0.1.example"] {
            assert!(!is_safe(&from(elsewhere)), "{elsewhere}");
        }
        assert!(!is_safe(&from("::1").hostaddr([203, 0, 113, 7])));
        // A name that would break an address made from it.
        assert!(is_safe(&from("localhost").username("name:99999/")));
    }
}
