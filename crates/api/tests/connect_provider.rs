//! The owner connects a provider of models with a key, over HTTP (step 3.4).
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one connect_provider` finds them.
mod connect_provider {
    use std::io::{self, Write};
    use std::sync::Mutex;
    use std::sync::atomic::Ordering;

    use growthos_connect::providers::NotTaken;
    use growthos_domain::WorkspaceId;
    use growthos_store::testing;
    use serde_json::{Value, json};

    use super::common::{Answer, Running};

    /// Invented. No service knows it. With a sign in every few letters, so that a part of it is found nowhere else.
    const KEY: &str = "Q7~vX!2m~Z9!kP~4t!Lw~8R!jH";
    const PATH: &str = "/api/v1/access/providers";

    /// Everything that any part of the program logs, also what production leaves out.
    static LOG: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    struct Log;

    impl Write for Log {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            Write::write(&mut *LOG.lock().unwrap(), bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn body(key: &str, limit: i64) -> Value {
        json!({ "name": "Mistral", "key": key, "limitCents": limit })
    }

    async fn connect(app: &Running, cookie: &str, body: &Value) -> Answer {
        app.ask("POST", PATH, cookie, &body.to_string()).await
    }

    /// How many providers, models and keys there are, and how often the log says that one was connected.
    async fn kept(app: &Running) -> [i64; 4] {
        let store = app.database.store();
        let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
        let (providers, models, keys, noted) = sqlx::query_as(
            "select (select count(*) from app.providers), (select count(*) from app.models),
                    (select count(*) from app.secrets where kind = 'provider_key'),
                    (select count(*) from app.audit_log where event = 'provider_connected')",
        )
        .fetch_one(work.connection())
        .await
        .unwrap();
        [providers, models, keys, noted]
    }

    #[tokio::test]
    async fn a_right_key_connects_the_provider_and_is_in_no_answer_and_no_log() {
        tracing_subscriber::fmt()
            .with_max_level(tracing_subscriber::filter::LevelFilter::TRACE)
            .with_ansi(false)
            .with_writer(|| Log)
            .init();
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        // A space and the end of the line came along when it was copied.
        let answer = connect(&app, &cookie, &body(&format!(" {KEY}\n"), 30_000)).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let [provider] = &answer.body["providers"].as_array().unwrap()[..] else {
            panic!("one provider: {}", answer.body)
        };
        assert_eq!(
            (
                &provider["name"],
                &provider["connected"],
                &provider["limit"]["cents"]
            ),
            (&json!("Mistral"), &json!(true), &json!(30_000))
        );
        // Until the owner says that EFTA counts, its models see no personal data (F24).
        assert_eq!(provider["hosted"], "eu-and-efta");
        assert_eq!(answer.body["canConnect"], json!([]));
        assert_eq!(kept(&app).await, [1, 2, 1, 1]);
        let models = app.ask("GET", "/api/v1/models", &cookie, "").await.body;

        // It is connected, so another key changes nothing here.
        let again = connect(&app, &cookie, &body(KEY, 50_000)).await;
        assert_eq!(
            (again.status, &again.body["type"]),
            (409, &json!("provider-connected"))
        );
        assert_eq!(kept(&app).await, [1, 2, 1, 1]);

        for said in [&answer.body, &again.body, &models] {
            testing::holds_none_of(KEY.as_bytes(), said.to_string().as_bytes(), "an answer");
        }
        let log = LOG.lock().unwrap().clone();
        assert!(
            !log.is_empty(),
            "nothing was logged, so this proves nothing"
        );
        testing::holds_none_of(KEY.as_bytes(), &log, "the log");
    }

    /// The reason is in our words, and nothing is kept.
    #[tokio::test]
    async fn a_key_that_was_not_taken_leaves_nothing_behind() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        for (why, says) in [
            (NotTaken::Refused, "key-refused"),
            (NotTaken::NoMoney, "key-without-money"),
            (NotTaken::NotAllowed, "key-not-allowed"),
            (NotTaken::NoAnswer, "provider-silent"),
        ] {
            *app.provider.not_taken.lock().unwrap() = Some(why);
            let answer = connect(&app, &cookie, &body(KEY, 30_000)).await;
            assert_eq!(
                (answer.status, &answer.body["type"]),
                (422, &json!(says)),
                "{}",
                answer.body
            );
        }
        assert_eq!(kept(&app).await, [0; 4]);
        // The next one is right.
        *app.provider.not_taken.lock().unwrap() = None;
        assert_eq!(connect(&app, &cookie, &body(KEY, 30_000)).await.status, 200);
    }

    /// Only the owner, only a provider that Growth OS knows, and only what the page asks for.
    #[tokio::test]
    async fn nonsense_is_refused_before_a_key_is_tried() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        assert_eq!(connect(&app, "", &body(KEY, 30_000)).await.status, 401);
        let mut unknown = body(KEY, 30_000);
        unknown["name"] = "https://somewhere.example".into();
        assert_eq!(connect(&app, &cookie, &unknown).await.status, 404);
        for nonsense in [
            body("", 30_000),
            body(" \n ", 30_000),
            body(&"x".repeat(1_001), 30_000),
            body(KEY, 0),
            body(KEY, 150),
            body(KEY, -30_000),
            json!({ "name": "Mistral", "key": 7, "limitCents": 30_000 }),
        ] {
            let answer = connect(&app, &cookie, &nonsense).await;
            assert_eq!(answer.body["type"], "unreadable-request", "{nonsense}");
        }
        assert_eq!(app.provider.tried.load(Ordering::SeqCst), 0);
        assert_eq!(kept(&app).await, [0; 4]);
    }

    async fn replace(app: &Running, cookie: &str, id: &str, key: &str) -> Answer {
        let body = json!({ "key": key }).to_string();
        app.ask("PUT", &format!("{PATH}/{id}/key"), cookie, &body)
            .await
    }

    async fn secret(app: &Running) -> uuid::Uuid {
        let store = app.database.store();
        let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
        sqlx::query_scalar("select id from app.secrets where kind = 'provider_key'")
            .fetch_one(work.connection())
            .await
            .unwrap()
    }

    /// One key at a time: the old one is gone, and a refused one changes nothing.
    #[tokio::test]
    async fn another_key_takes_the_place_of_the_old_one_only_when_it_is_right() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        let page = connect(&app, &cookie, &body(KEY, 30_000)).await.body;
        let provider = &page["providers"][0];
        assert!(provider["keySavedAt"].is_string());
        let id = provider["id"].as_str().unwrap();
        let first = secret(&app).await;

        *app.provider.not_taken.lock().unwrap() = Some(NotTaken::Refused);
        let refused = replace(&app, &cookie, id, "another key").await;
        assert_eq!(
            (refused.status, &refused.body["type"]),
            (422, &json!("key-refused"))
        );
        assert_eq!(secret(&app).await, first);

        *app.provider.not_taken.lock().unwrap() = None;
        let taken = replace(&app, &cookie, id, " another key\n").await;
        assert_eq!(taken.status, 200, "{}", taken.body);
        // The limit stays what it was.
        assert_eq!(taken.body["providers"][0]["limit"]["cents"], 30_000);
        assert_ne!(secret(&app).await, first);
        assert_eq!(kept(&app).await, [1, 2, 1, 1]);
        let store = app.database.store();
        let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
        let noted: Vec<(String, String)> = sqlx::query_as(
            "select actor, detail::text from app.audit_log where event = 'provider_key_replaced'",
        )
        .fetch_all(work.connection())
        .await
        .unwrap();
        let [(actor, detail)] = &noted[..] else {
            panic!("once in the log")
        };
        assert_eq!(actor, "owner");
        assert!(detail.contains(id) && !detail.contains("another key"));
    }

    /// Only the owner, and only for a provider that has a key.
    #[tokio::test]
    async fn no_key_is_tried_for_a_provider_that_is_not_connected() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        let nobody = uuid::Uuid::now_v7().to_string();
        assert_eq!(replace(&app, &cookie, &nobody, KEY).await.status, 404);
        let store = app.database.store();
        let mut work = store.begin(WorkspaceId::FIRST).await.unwrap();
        sqlx::query(
            "insert into app.providers (id, name, hosted_in_eu) values ($1, 'Mistral', false)",
        )
        .bind(uuid::Uuid::parse_str(&nobody).unwrap())
        .execute(work.connection())
        .await
        .unwrap();
        work.commit().await.unwrap();
        assert_eq!(replace(&app, &cookie, &nobody, KEY).await.status, 404);
        assert_eq!(replace(&app, "", &nobody, KEY).await.status, 401);
        assert_eq!(
            replace(&app, &cookie, &nobody, " ").await.body["type"],
            "unreadable-request"
        );
        assert_eq!(app.provider.tried.load(Ordering::SeqCst), 0);
        assert_eq!(kept(&app).await, [1, 0, 0, 0]);
    }
}
