//! How the owner connects a provider of models with a key (F72, F74). Against a server on this machine, with an
//! invented key.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use growthos_connect::models::Connected;
use growthos_connect::providers::anthropic::Anthropic;
use growthos_connect::providers::deepseek::DeepSeek;
use growthos_connect::providers::google::Google;
use growthos_connect::providers::mistral::Mistral;
use growthos_connect::providers::openai::OpenAi;
use growthos_connect::providers::{self, Connects, Known, NotTaken};
use growthos_connect::vault::{Of, Secret, Vault};
use growthos_domain::models::Models;
use growthos_domain::{Currency, MemberId, Money, SecretId, WorkspaceId};
use growthos_store::Work;
use growthos_store::testing::TestDatabase;
use sqlx::{Connection, PgConnection};
use time::OffsetDateTime;
use time::macros::datetime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use uuid::Uuid;

const NOW: OffsetDateTime = datetime!(2026-12-30 09:20 UTC);
const LIMIT: Money = Money {
    cents: 30_000,
    currency: Currency::EUR,
};

fn key() -> Secret {
    Secret::new("an invented key".to_owned())
}

/// Says the same to everybody, and remembers what it was asked.
async fn server(says: String) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let remember = asked.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = Vec::new();
            let mut part = [0; 1_024];
            while !request.ends_with(b"\r\n\r\n") {
                match stream.read(&mut part).await {
                    Ok(length @ 1..) => request.extend_from_slice(&part[..length]),
                    _ => break,
                }
            }
            remember
                .lock()
                .unwrap()
                .push(String::from_utf8(request).unwrap());
            let _ = stream.write_all(says.as_bytes()).await;
        }
    });
    (address, asked)
}

fn answer(status: &str, body: &str) -> String {
    let length = body.len();
    format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}")
}

#[tokio::test]
async fn connect_provider_tries_a_key_without_asking_a_model() {
    let (address, asked) = server(answer("200 OK", r#"{"object": "list", "data": []}"#)).await;
    let mistral = Mistral::for_test(&address).unwrap();
    assert_eq!(mistral.try_key(&key()).await, Ok(()));
    let asked = asked.lock().unwrap().clone();
    let [request] = &asked[..] else {
        panic!("one call")
    };
    assert!(request.starts_with("GET /v1/models HTTP/1.1\r\n"));
    assert!(request.contains("authorization: Bearer an invented key\r\n"));
}

#[tokio::test]
async fn connect_provider_tries_a_key_of_the_others_in_the_same_way() {
    for (status, tried) in [
        ("200 OK", Ok(())),
        ("401 Unauthorized", Err(NotTaken::Refused)),
        ("403 Forbidden", Err(NotTaken::NotAllowed)),
        ("429 Too Many Requests", Err(NotTaken::NoAnswer)),
    ] {
        let (address, asked) = server(answer(status, "{}")).await;
        let openai = OpenAi::for_test(&address).unwrap();
        assert_eq!(openai.try_key(&key()).await, tried, "{status}");
        let anthropic = Anthropic::for_test(&address).unwrap();
        assert_eq!(anthropic.try_key(&key()).await, tried, "{status}");
        let deepseek = DeepSeek::for_test(&address).unwrap();
        assert_eq!(deepseek.try_key(&key()).await, tried, "{status}");
        let mut asked = asked.lock().unwrap().clone();
        assert_eq!(asked.len(), 3);
        // It has no version in its address.
        let last = asked.pop().unwrap();
        assert!(last.starts_with("GET /models HTTP/1.1\r\n"));
        assert!(last.contains("authorization: Bearer an invented key\r\n"));
        for (request, key) in asked.iter().zip(["authorization: Bearer", "x-api-key:"]) {
            assert!(request.starts_with("GET /v1/models HTTP/1.1\r\n"));
            assert!(request.contains(&format!("{key} an invented key\r\n")));
        }
        assert!(asked[1].contains("anthropic-version: 2026-10-21\r\n"));
    }
}

#[tokio::test]
async fn connect_provider_tries_a_key_of_google() {
    let (address, asked) = server(answer("200 OK", "{}")).await;
    let google = Google::for_test(&address).unwrap();
    assert_eq!(google.try_key(&key()).await, Ok(()));
    let asked = asked.lock().unwrap().clone();
    assert!(asked[0].starts_with("GET /v1beta/models HTTP/1.1\r\n"));
    assert!(asked[0].contains("x-goog-api-key: an invented key\r\n"));
}

/// Such a key is right, so nobody should read that the provider was silent. The others have none like it.
#[tokio::test]
async fn connect_provider_tells_a_key_for_a_whole_organization_apart() {
    let (address, _) = server(answer("400 Bad Request", "{}")).await;
    let anthropic = Anthropic::for_test(&address).unwrap();
    let why = NotTaken::ForManyWorkspaces;
    assert_eq!(anthropic.try_key(&key()).await, Err(why));
    let openai = OpenAi::for_test(&address).unwrap();
    assert_eq!(openai.try_key(&key()).await, Err(NotTaken::NoAnswer));
    // Google says the same of a key that is wrong.
    let google = Google::for_test(&address).unwrap();
    assert_eq!(google.try_key(&key()).await, Err(NotTaken::Refused));
    let unpaid = r#"{"error": {"code": 400, "status": "FAILED_PRECONDITION", "message": "No."}}"#;
    let (address, _) = server(answer("400 Bad Request", unpaid)).await;
    let google = Google::for_test(&address).unwrap();
    assert_eq!(google.try_key(&key()).await, Err(NotTaken::NoMoney));
}

/// R-20, R-26: whoever adds a provider has to say here where it runs and what it costs.
#[test]
fn connect_provider_knows_the_place_and_the_prices_of_each_one() {
    let all = providers::all().unwrap();
    let all: Vec<_> = all.iter().map(|one| one.known()).collect();
    let places: Vec<_> = all.iter().map(|one| (one.name, one.hosted_in_eu)).collect();
    assert_eq!(
        places,
        [
            ("Mistral", true),
            ("OpenAI", false),
            ("Anthropic", false),
            ("DeepSeek", false),
            ("Google", false)
        ]
    );
    // What a limit counts with, in cents for a million tokens in and out. The documentation of each provider says it, and
    // `integrations.md` how it was rounded. A dollar counts as €0.95 (R-26).
    let prices: Vec<_> = all
        .iter()
        .flat_map(|one| one.models)
        .map(|(name, price)| (*name, price.input_cents, price.output_cents))
        .collect();
    assert_eq!(
        prices,
        [
            ("mistral-large-4-0", 66, 197),
            ("mistral-small-2603", 15, 57),
            ("gpt-6.2-sol", 190, 950),
            ("gpt-6-luna", 10, 48),
            ("claude-opus-5-6", 380, 1_900),
            ("claude-sonnet-5-6", 190, 950),
            ("claude-haiku-5-5", 10, 48),
            ("deepseek-v4-pro", 126, 377),
            ("deepseek-flash", 29, 114),
            ("gemini-4-carbon", 380, 1_900),
            ("gemini-helium", 143, 713),
            ("gemini-3.5-flash-lite", 29, 238),
        ]
    );
    // The agents have limits in euros, so a model that is paid in anything else could never be chosen (R-26).
    for (_, price) in all.iter().flat_map(|one| one.models) {
        assert_eq!(price.currency, Currency::EUR);
    }
}

/// What says nothing about the key is never told as a refused key.
#[tokio::test]
async fn connect_provider_says_why_a_key_was_not_taken() {
    let (elsewhere, never) = server(answer("200 OK", "{}")).await;
    let moved = format!(
        "HTTP/1.1 307 Temporary Redirect\r\nLocation: {elsewhere}/v1/models\r\nContent-Length: 0\r\n\r\n"
    );
    for (says, why) in [
        (
            answer("401 Unauthorized", r#"{"detail": "Invalid API Key"}"#),
            NotTaken::Refused,
        ),
        (answer("402 Payment Required", "{}"), NotTaken::NoMoney),
        (answer("403 Forbidden", "{}"), NotTaken::NotAllowed),
        (answer("429 Too Many Requests", "{}"), NotTaken::NoAnswer),
        (
            answer("500 Internal Server Error", "{}"),
            NotTaken::NoAnswer,
        ),
        (moved, NotTaken::NoAnswer),
        (String::new(), NotTaken::NoAnswer),
    ] {
        let (address, _) = server(says).await;
        let mistral = Mistral::for_test(&address).unwrap();
        assert_eq!(mistral.try_key(&key()).await, Err(why));
    }
    assert!(never.lock().unwrap().is_empty(), "the key went on");
    // Nobody is asked with what cannot be a key.
    let (address, asked) = server(answer("200 OK", "{}")).await;
    let mistral = Mistral::for_test(&address).unwrap();
    let lines = Secret::new("two\nlines".to_owned());
    assert_eq!(mistral.try_key(&lines).await, Err(NotTaken::Refused));
    assert!(asked.lock().unwrap().is_empty());
}

/// The page waits ten seconds. By then the owner has to read that the provider was silent.
#[tokio::test]
async fn connect_provider_gives_up_on_a_silent_one_before_the_page_does() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let mistral = Mistral::for_test(&address).unwrap();
    let key = key();
    let tried = tokio::time::timeout(Duration::from_secs(9), mistral.try_key(&key)).await;
    assert_eq!(tried, Ok(Err(NotTaken::NoAnswer)));
}

struct Desk {
    database: TestDatabase,
    workspace: WorkspaceId,
    owner: MemberId,
    vault: Vault,
}

impl Desk {
    async fn new() -> Self {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let owner = Uuid::now_v7();
        let mut work = database.store().begin(workspace).await.unwrap();
        sqlx::query(
            "insert into app.members (id, email, role) values ($1, 'owner@example.com', 'owner')",
        )
        .bind(owner)
        .execute(work.connection())
        .await
        .unwrap();
        work.commit().await.unwrap();
        Self {
            database,
            workspace,
            owner: owner.into(),
            vault: Vault::for_test().unwrap(),
        }
    }

    async fn work(&self) -> Work {
        self.database.store().begin(self.workspace).await.unwrap()
    }

    /// Whether this call connected it.
    async fn connect(&self) -> bool {
        self.connect_as(Mistral::new().unwrap().known()).await
    }

    async fn connect_as(&self, known: Known) -> bool {
        let (secret, mut work) = (key(), self.work().await);
        let who = (self.owner, NOW);
        let made = providers::connect(&mut work, &self.vault, known, (&secret, LIMIT), who).await;
        work.commit().await.unwrap();
        made.unwrap().is_some()
    }
}

#[tokio::test]
async fn connect_provider_makes_its_models_ready_and_writes_who_did_it() {
    let desk = Desk::new().await;
    assert!(desk.connect().await);
    let mut work = desk.work().await;
    let (id, secret, in_eu, cents): (Uuid, Uuid, bool, i64) = sqlx::query_as(
        "select id, secret_id, hosted_in_eu, limit_cents from app.providers where name = 'Mistral'",
    )
    .fetch_one(work.connection())
    .await
    .unwrap();
    // R-20: it also runs in EFTA, which the owner counts as in the EU (F24).
    assert_eq!((in_eu, cents), (true, 30_000));
    let of = Of::Provider(id.into());
    let opened = desk.vault.open(&mut work, SecretId::from(secret), of).await;
    assert!(opened.unwrap().is_some());
    let models: Vec<(String, bool, i64, i64, String)> = sqlx::query_as(
        "select name, allowed_for_personal_data, input_cents, output_cents, currency::text
           from app.models where provider_id = $1 order by name",
    )
    .bind(id)
    .fetch_all(work.connection())
    .await
    .unwrap();
    let euros =
        |name: &str, input, output| (name.to_owned(), true, input, output, "EUR".to_owned());
    assert_eq!(
        models,
        [
            euros("mistral-large-4-0", 66, 197),
            euros("mistral-small-2603", 15, 57),
        ]
    );
    let log: Vec<(String, Uuid, String)> = sqlx::query_as(
        "select event, actor_id, detail::jsonb ->> 'provider' from app.audit_log order by id",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    let by_owner = |event: &str| (event.to_owned(), Uuid::from(desk.owner), id.to_string());
    assert_eq!(
        log,
        [
            by_owner("provider_connected"),
            by_owner("provider_limit_changed"),
        ]
    );
    // It is connected, so this one changes nothing. Another key takes the place of the first in its own step.
    drop(work);
    assert!(!desk.connect().await);
    let mut work = desk.work().await;
    let same: Uuid = sqlx::query_scalar("select secret_id from app.providers")
        .fetch_one(work.connection())
        .await
        .unwrap();
    assert_eq!(same, secret);
}

#[tokio::test]
async fn connect_provider_from_two_windows_connects_it_once() {
    let desk = Desk::new().await;
    let (one, two) = tokio::join!(desk.connect(), desk.connect());
    assert!(one != two, "{one} {two}");
    let mut work = desk.work().await;
    let keys: i64 =
        sqlx::query_scalar("select count(*) from app.secrets where kind = 'provider_key'")
            .fetch_one(work.connection())
            .await
            .unwrap();
    assert_eq!(keys, 1);
}

/// R-20: neither model of one outside the EU may see personal data, and the ones of Mistral still may.
#[tokio::test]
async fn connect_provider_r20_keeps_personal_data_from_the_others() {
    let desk = Desk::new().await;
    assert!(desk.connect().await);
    assert!(desk.connect_as(OpenAi::new().unwrap().known()).await);
    assert!(desk.connect_as(Anthropic::new().unwrap().known()).await);
    assert!(desk.connect_as(DeepSeek::new().unwrap().known()).await);
    assert!(desk.connect_as(Google::new().unwrap().known()).await);
    let connected = Connected {
        store: desk.database.store().clone(),
        workspace: desk.workspace,
        asks: None,
    };
    let offers = connected.all().await.unwrap();
    let mut may: Vec<_> = offers
        .iter()
        .map(|one| (one.name.as_str(), one.model.may_see_personal_data()))
        .collect();
    may.sort_unstable();
    assert_eq!(
        may,
        [
            ("claude-haiku-5-5", false),
            ("claude-opus-5-6", false),
            ("claude-sonnet-5-6", false),
            ("deepseek-flash", false),
            ("deepseek-v4-pro", false),
            ("gemini-3.5-flash-lite", false),
            ("gemini-4-carbon", false),
            ("gemini-helium", false),
            ("gpt-6-luna", false),
            ("gpt-6.2-sol", false),
            ("mistral-large-4-0", true),
            ("mistral-small-2603", true),
        ]
    );
}

/// One that is known without a key, for example from the example data, keeps its models and what they cost. Where it runs is
/// what the program knows, whatever was written down before (R-20).
#[tokio::test]
async fn connect_provider_takes_over_one_that_had_no_key() {
    let desk = Desk::new().await;
    let id = Uuid::now_v7();
    let mut work = desk.work().await;
    for insert in [
        "insert into app.providers (id, name, hosted_in_eu) values ($1, 'Mistral', true)",
        "insert into app.models (id, provider_id, name, kind, hosted_in_eu, allowed_for_personal_data,
                                 input_cents, output_cents, currency)
         values (gen_random_uuid(), $1, 'Older', 'language', true, true, 1, 1, 'EUR'),
                (gen_random_uuid(), $1, 'mistral-large-4-0', 'language', true, true, 0, 0, 'USD')",
    ] {
        sqlx::query(insert)
            .bind(id)
            .execute(work.connection())
            .await
            .unwrap();
    }
    work.commit().await.unwrap();
    let abroad = Known {
        hosted_in_eu: false,
        ..Mistral::new().unwrap().known()
    };
    assert!(desk.connect_as(abroad).await);
    let mut work = desk.work().await;
    let all: Vec<(Uuid, bool)> =
        sqlx::query_as("select id, secret_id is not null from app.providers")
            .fetch_all(work.connection())
            .await
            .unwrap();
    assert_eq!(all, [(id, true)]);
    drop(work);
    let connected = Connected {
        store: desk.database.store().clone(),
        workspace: desk.workspace,
        asks: None,
    };
    let offers = connected.all().await.unwrap();
    assert_eq!(offers.len(), 3);
    for offer in &offers {
        assert!(!offer.model.may_see_personal_data(), "{}", offer.name);
        // The price is what the program knows too, or its limit would never stop it (R-26).
        if offer.name == "mistral-large-4-0" {
            let price = offer.model.price;
            let is = (price.input_cents, price.output_cents, price.currency);
            assert_eq!(is, (66, 197, Currency::EUR));
        }
    }
    // The program knows better later. Another key is the moment at which that is written down.
    let mut work = desk.work().await;
    let known = Mistral::new().unwrap().known();
    let who = (desk.owner, NOW);
    let replaced =
        providers::replace_key(&mut work, &desk.vault, (id.into(), known), &key(), who).await;
    assert!(replaced.unwrap());
    work.commit().await.unwrap();
    // Only the ones that the program knows may see personal data now, whatever was written down for another one (R-20).
    let offers = connected.all().await.unwrap();
    for offer in &offers {
        assert_eq!(
            offer.model.may_see_personal_data(),
            offer.name != "Older",
            "{}",
            offer.name
        );
    }
}

/// R-20: a Mistral that was there before the owner's answer says the right place now. Its models see personal data only
/// from its next key on, because that is where the owner reads what to turn off first (F24).
#[tokio::test]
async fn connect_provider_r20_corrects_the_place_and_opens_nothing() {
    let desk = Desk::new().await;
    let abroad = Known {
        hosted_in_eu: false,
        ..Mistral::new().unwrap().known()
    };
    assert!(desk.connect_as(abroad).await);
    let mut work = desk.work().await;
    sqlx::query(
        "insert into app.models (id, provider_id, name, kind, hosted_in_eu, allowed_for_personal_data,
                                 input_cents, output_cents, currency)
         select gen_random_uuid(), id, 'Older', 'language', true, true, 1, 1, 'EUR'
           from app.providers where name = 'Mistral'",
    )
    .execute(work.connection())
    .await
    .unwrap();
    work.commit().await.unwrap();
    let mut owner = PgConnection::connect(&desk.database.url()).await.unwrap();
    sqlx::raw_sql(include_str!("../../../migrations/0025_mistral_place.sql"))
        .execute(&mut owner)
        .await
        .unwrap();
    let places: Vec<(String, bool, bool, bool)> = sqlx::query_as(
        "select m.name, p.hosted_in_eu, m.hosted_in_eu, m.allowed_for_personal_data
           from app.models m join app.providers p on p.id = m.provider_id order by m.name collate \"C\"",
    )
    .fetch_all(&mut owner)
    .await
    .unwrap();
    let is = |name: &str, in_eu| (name.to_owned(), in_eu, in_eu, false);
    assert_eq!(
        places,
        [
            is("Older", true),
            is("mistral-large-4-0", true),
            is("mistral-small-2603", true),
        ]
    );
}

/// A provider can lose its key in another window while a new one is tried. Then nothing is stored.
#[tokio::test]
async fn connect_provider_replaces_no_key_where_there_is_none() {
    let desk = Desk::new().await;
    let mut work = desk.work().await;
    let id = Uuid::now_v7();
    sqlx::query("insert into app.providers (id, name, hosted_in_eu) values ($1, 'Mistral', false)")
        .bind(id)
        .execute(work.connection())
        .await
        .unwrap();
    let who = (desk.owner, NOW);
    let known = Mistral::new().unwrap().known();
    for provider in [id, Uuid::now_v7()] {
        let replaced = providers::replace_key(
            &mut work,
            &desk.vault,
            (provider.into(), known),
            &key(),
            who,
        )
        .await;
        assert!(!replaced.unwrap());
    }
    let kept: i64 = sqlx::query_scalar(
        "select (select count(*) from app.secrets where kind = 'provider_key')
              + (select count(*) from app.audit_log)",
    )
    .fetch_one(work.connection())
    .await
    .unwrap();
    assert_eq!(kept, 0);
}
