//! The store against a real Postgres. Each test has a database of its own.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::collections::BTreeSet;

use growthos_domain::WorkspaceId;
use growthos_store::Store;
use growthos_store::testing::TestDatabase;
use sqlx::Row;
use uuid::Uuid;

/// Makes a workspace with one member and returns the ids of both.
async fn workspace_with_member(store: &Store, email: &str) -> (WorkspaceId, Uuid) {
    let workspace = store.create_workspace(email).await.expect("a workspace");
    let member = Uuid::now_v7();
    let mut work = store.begin(workspace).await.expect("a transaction");
    sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
        .bind(member)
        .bind(email)
        .execute(work.connection())
        .await
        .expect("a member");
    work.commit().await.expect("it is saved");
    (workspace, member)
}

async fn emails(store: &Store, workspace: WorkspaceId) -> Vec<String> {
    let mut work = store.begin(workspace).await.expect("a transaction");
    // On purpose without a word about the workspace.
    sqlx::query_scalar("select email::text from app.members order by email")
        .fetch_all(work.connection())
        .await
        .expect("the members")
}

#[tokio::test]
async fn the_identity_tables_exist() {
    let database = TestDatabase::new().await;
    let workspace = database.store().create_workspace("One").await.unwrap();
    let mut work = database.store().begin(workspace).await.unwrap();
    let tables: BTreeSet<String> =
        sqlx::query_scalar("select tablename::text from pg_tables where schemaname = 'app'")
            .fetch_all(work.connection())
            .await
            .unwrap()
            .into_iter()
            .collect();
    assert_eq!(
        tables,
        ["members", "sessions", "sign_in_links", "workspaces"]
            .map(String::from)
            .into()
    );
}

/// Covers every table there will ever be, so that a new one cannot be added without its guard.
#[tokio::test]
async fn d7_every_table_is_closed_to_other_workspaces() {
    let database = TestDatabase::new().await;
    let workspace = database.store().create_workspace("One").await.unwrap();
    let mut work = database.store().begin(workspace).await.unwrap();
    let tables = sqlx::query(
        "select c.relname::text as name,
                c.relrowsecurity and c.relforcerowsecurity as guarded,
                (select array_agg(pg_get_expr(p.polqual, p.polrelid) || ' / '
                                  || pg_get_expr(p.polwithcheck, p.polrelid))
                   from pg_policy p where p.polrelid = c.oid) as policies,
                exists (select from pg_attribute a
                         where a.attrelid = c.oid and a.attname = 'workspace_id'
                           and a.attnotnull and not a.attisdropped) as has_workspace
           from pg_class c
          where c.relnamespace = 'app'::regnamespace and c.relkind in ('r', 'p')",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    assert!(!tables.is_empty());
    for table in tables {
        let name: String = table.get("name");
        let column = if name == "workspaces" {
            "id"
        } else {
            "workspace_id"
        };
        let rule = format!("({column} = app.current_workspace())");
        assert!(table.get::<bool, _>("guarded"), "{name} has no guard");
        assert_eq!(
            table.get::<Option<Vec<String>>, _>("policies"),
            Some(vec![format!("{rule} / {rule}")]),
            "{name} has another rule"
        );
        assert!(
            name == "workspaces" || table.get::<bool, _>("has_workspace"),
            "{name} has no workspace_id"
        );
    }
}

#[tokio::test]
async fn d7_a_query_that_forgets_the_workspace_reads_only_its_own() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let (two, _) = workspace_with_member(store, "two@example.com").await;
    assert_eq!(emails(store, one).await, ["one@example.com"]);
    assert_eq!(emails(store, two).await, ["two@example.com"]);
    let nobody = WorkspaceId::from(Uuid::now_v7());
    assert!(emails(store, nobody).await.is_empty());
}

#[tokio::test]
async fn d7_a_change_that_forgets_the_workspace_touches_only_its_own() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let (two, _) = workspace_with_member(store, "two@example.com").await;

    let mut work = store.begin(one).await.unwrap();
    let changed = sqlx::query("update app.members set look = 'night'")
        .execute(work.connection())
        .await
        .unwrap();
    assert_eq!(changed.rows_affected(), 1);
    let removed = sqlx::query("delete from app.members")
        .execute(work.connection())
        .await
        .unwrap();
    assert_eq!(removed.rows_affected(), 1);
    work.commit().await.unwrap();

    assert!(emails(store, one).await.is_empty());
    assert_eq!(emails(store, two).await, ["two@example.com"]);
}

#[tokio::test]
async fn d7_a_row_cannot_be_put_in_another_workspace() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let (two, _) = workspace_with_member(store, "two@example.com").await;
    let mut work = store.begin(one).await.unwrap();
    let error = sqlx::query(
        "insert into app.members (id, workspace_id, email, role) values ($1, $2, 'x@example.com', 'owner')",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(two))
    .execute(work.connection())
    .await
    .expect_err("another workspace is closed");
    assert!(error.to_string().contains("row-level security"), "{error}");
}

#[tokio::test]
async fn d7_a_session_cannot_belong_to_a_member_of_another_workspace() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let (_, stranger) = workspace_with_member(store, "two@example.com").await;
    let mut work = store.begin(one).await.unwrap();
    let error = sqlx::query(
        "insert into app.sessions (id, member_id, token_hash, expires_at, last_seen_at)
         values ($1, $2, $3, now(), now())",
    )
    .bind(Uuid::now_v7())
    .bind(stranger)
    .bind([7_u8; 32].as_slice())
    .execute(work.connection())
    .await
    .expect_err("the member is not in this workspace");
    assert!(error.to_string().contains("foreign key"), "{error}");
}

#[tokio::test]
async fn work_that_is_not_committed_leaves_no_trace() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let mut work = store.begin(one).await.unwrap();
    sqlx::query("delete from app.members")
        .execute(work.connection())
        .await
        .unwrap();
    drop(work);
    assert_eq!(emails(store, one).await, ["one@example.com"]);
}

#[tokio::test]
async fn one_address_is_one_member_however_it_is_written() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let mut work = store.begin(one).await.unwrap();
    let error = sqlx::query(
        "insert into app.members (id, email, role) values ($1, 'One@Example.com', 'owner')",
    )
    .bind(Uuid::now_v7())
    .execute(work.connection())
    .await
    .expect_err("the address is taken");
    assert!(error.to_string().contains("unique"), "{error}");
}

#[tokio::test]
async fn migrating_twice_changes_nothing() {
    let database = TestDatabase::new().await;
    let (one, _) = workspace_with_member(database.store(), "one@example.com").await;
    database.store().migrate().await.expect("a second time");
    assert_eq!(emails(database.store(), one).await, ["one@example.com"]);
}

/// A view reads past the guard with the rights of its owner, unless it says otherwise.
#[tokio::test]
async fn d7_no_view_reads_past_the_guard() {
    let database = TestDatabase::new().await;
    let workspace = database.store().create_workspace("One").await.unwrap();
    let mut work = database.store().begin(workspace).await.unwrap();
    let open: Vec<String> = sqlx::query_scalar(
        "select relname::text from pg_class
          where relnamespace = 'app'::regnamespace and relkind in ('v', 'm', 'f')
            and not coalesce('security_invoker=true' = any (reloptions), false)",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    assert!(open.is_empty(), "{open:?} show rows of every workspace");
}

/// Postgres checks a foreign key past the guard, so the key itself must name the workspace.
#[tokio::test]
async fn d7_every_foreign_key_names_the_workspace() {
    let database = TestDatabase::new().await;
    let workspace = database.store().create_workspace("One").await.unwrap();
    let mut work = database.store().begin(workspace).await.unwrap();
    let keys: Vec<(String, bool)> = sqlx::query_as(
        "select k.conrelid::regclass || ' ' || pg_get_constraintdef(k.oid),
                exists (select from unnest(k.conkey, k.confkey) as pair (here, there)
                          join pg_attribute a on a.attrelid = k.conrelid and a.attnum = pair.here
                          join pg_attribute b on b.attrelid = k.confrelid and b.attnum = pair.there
                         where a.attname = 'workspace_id'
                           and b.attname = case k.confrelid when 'app.workspaces'::regclass
                                                then 'id' else 'workspace_id' end)
           from pg_constraint k
          where k.contype = 'f' and k.connamespace = 'app'::regnamespace",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    assert!(!keys.is_empty());
    for (key, names_it) in keys {
        assert!(names_it, "{key}");
    }
}

#[tokio::test]
async fn a_commit_after_a_failed_query_is_an_error() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let mut work = store.begin(one).await.unwrap();
    sqlx::query("update app.members set email = 'new@example.com'")
        .execute(work.connection())
        .await
        .unwrap();
    let failed = sqlx::query("insert into app.workspaces (id, name) values ($1, '')")
        .bind(Uuid::from(one))
        .execute(work.connection())
        .await;
    assert!(failed.is_err());
    // Postgres answers such a commit by undoing everything, without calling it an error.
    assert!(work.commit().await.is_err());
    assert_eq!(emails(store, one).await, ["one@example.com"]);
}

#[tokio::test]
async fn work_that_ended_its_own_transaction_cannot_be_committed() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let mut work = store.begin(one).await.unwrap();
    sqlx::query("rollback")
        .execute(work.connection())
        .await
        .unwrap();
    assert!(work.commit().await.is_err());
}

#[tokio::test]
async fn d7_what_outlives_a_transaction_does_not_reach_the_next_one() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let (one, _) = workspace_with_member(store, "one@example.com").await;
    let (two, _) = workspace_with_member(store, "two@example.com").await;
    for _ in 0..5 {
        let mut work = store.begin(one).await.unwrap();
        for leftover in [
            "create temporary table kept as select email from app.members",
            "declare open_list cursor with hold for select email from app.members",
            "set app.note = 'something of workspace one'",
        ] {
            sqlx::query(leftover)
                .execute(work.connection())
                .await
                .unwrap();
        }
        work.commit().await.unwrap();
        for leftover in ["select email::text from kept", "fetch all from open_list"] {
            let mut work = store.begin(two).await.unwrap();
            let seen = sqlx::query(leftover).fetch_all(work.connection()).await;
            assert!(seen.is_err(), "{leftover} gave rows of another workspace");
        }
        let mut work = store.begin(two).await.unwrap();
        let note: Option<String> =
            sqlx::query_scalar("select nullif(current_setting('app.note', true), '')")
                .fetch_one(work.connection())
                .await
                .unwrap();
        assert_eq!(note, None);
    }
}

#[tokio::test]
async fn r19_a_test_database_does_not_print_its_password() {
    let database = TestDatabase::new().await;
    let shown = format!("{database:?}");
    assert!(!shown.contains("password"), "{shown}");
}

#[test]
fn d7_the_connections_cannot_be_reached_without_a_workspace() {
    trybuild::TestCases::new().compile_fail("tests/compile-fail/*.rs");
}
