//! The example data goes into an empty workspace, and into no other.
#![allow(clippy::unwrap_used)]

use growthos_domain::gate::Permission;
use growthos_gate::{Filter, State, inbox, question};
use growthos_runtime::example::{self, Error};
use growthos_runtime::records::{self, Health, Running, Stage};
use growthos_store::testing::TestDatabase;
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const NOW: OffsetDateTime = datetime!(2026-12-25 08:15 UTC);
const EXAMPLE: &str = include_str!("../../../seed/example.json");

#[tokio::test]
async fn the_example_data_is_what_the_frames_show() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let workspace = store.create_workspace("One").await.unwrap();
    let mut work = store.begin(workspace).await.unwrap();
    assert!(example::add(&mut work, EXAMPLE, NOW).await.unwrap());

    let businesses = records::businesses(&mut work).await.unwrap();
    assert_eq!(businesses.len(), 11);
    let known = |name: &str| businesses.iter().find(|one| one.name == name).unwrap();
    let invoices = known("Invoice check");
    assert_eq!(
        (invoices.stage, invoices.running, invoices.health),
        (Stage::Selling, Running::Fully, Some(Health::Good))
    );
    assert!(invoices.industry.is_some());
    let route = known("Route day");
    assert_eq!(
        (route.stage, route.running, route.health),
        (Stage::Validating, Running::None, Some(Health::Act))
    );

    let teams = records::teams(&mut work).await.unwrap();
    assert_eq!(teams.len(), 16);
    let ideas = teams.iter().find(|team| team.name == "Idea factory");
    let ideas = ideas.unwrap();
    assert_eq!(ideas.note.as_deref(), Some("Pains and ideas"));
    assert_eq!(ideas.health, Some(Health::Good));
    let agents = records::agents(&mut work).await.unwrap();
    assert_eq!(agents.len(), 36);
    let clara = agents.iter().find(|agent| agent.name == "Clara").unwrap();
    assert_eq!(clara.role, "Ads manager");
    assert_eq!(clara.business, Some(invoices.id));
    // Nothing invented may act alone or spend.
    assert!(
        agents
            .iter()
            .all(|agent| agent.permission == Permission::Ask)
    );
    // As in R6-Budgets, which has them in euros.
    let budgets: Vec<(String, i64, String)> = sqlx::query_as(
        "select name, budget_cents, currency::text from app.teams
          where budget_cents <> 0 order by name",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    let euros = |name: &str, euros: i64| (name.to_owned(), euros * 100, "EUR".to_owned());
    assert_eq!(
        budgets,
        [
            euros("Invoice check", 450),
            euros("Late payments", 900),
            euros("Quote maker", 300)
        ]
    );
    let limits: i64 = sqlx::query_scalar("select sum(monthly_limit_cents)::bigint from app.agents")
        .fetch_one(work.connection())
        .await
        .unwrap();
    assert_eq!(limits, 0);
    let mut bosses: Vec<String> = sqlx::query_scalar(
        "select a.name || ' ' || coalesce(b.name, 'the owner')
           from app.agents a left join app.agents b on b.id = a.reports_to
          where a.name in ('Clara', 'Maya', 'Otto', 'Diego', 'Ruth')",
    )
    .fetch_all(work.connection())
    .await
    .unwrap();
    bosses.sort();
    assert_eq!(
        bosses,
        [
            "Clara Maya",
            "Diego Noah",
            "Maya the owner",
            "Otto the owner",
            "Ruth Victoria"
        ]
    );
}

#[tokio::test]
async fn a_workspace_with_something_in_it_stays_as_it_is() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let workspace = store.create_workspace("One").await.unwrap();
    let mut work = store.begin(workspace).await.unwrap();
    records::add_industry(&mut work, "Real").await.unwrap();
    assert!(!example::add(&mut work, EXAMPLE, NOW).await.unwrap());
    assert!(records::businesses(&mut work).await.unwrap().is_empty());
}

/// As in `R1-Inbox` and `R1-Question`, however long after the day of the frames it is loaded.
#[tokio::test]
async fn the_example_questions_wait_for_the_owner() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let workspace = store.create_workspace("One").await.unwrap();
    let mut work = store.begin(workspace).await.unwrap();
    let later = Duration::hours(200);
    let now = NOW + later;
    assert!(example::add(&mut work, EXAMPLE, now).await.unwrap());

    let agents = records::agents(&mut work).await.unwrap();
    let questions = inbox(&mut work, now, now).await.unwrap();
    let shown: Vec<_> = questions
        .iter()
        .map(|one| {
            assert_eq!(one.state, State::Open);
            let agent = agents.iter().find(|agent| agent.id == one.agent).unwrap();
            assert_eq!(one.business, agent.business);
            (
                agent.name.as_str(),
                one.question.as_str(),
                one.filter,
                one.asked_at - later,
                one.expires_at.map(|at| at - later),
                one.always.is_some(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [
            (
                "Diego",
                "Sign in to the price data again?",
                Some(Filter::Access),
                datetime!(2026-12-24 12:12 UTC),
                None,
                false
            ),
            (
                "John",
                "Ask buyers for €190 a month?",
                Some(Filter::Money),
                datetime!(2026-12-24 14:05 UTC),
                None,
                false
            ),
            (
                "Clara",
                "Raise the ad budget from €450 to €600?",
                Some(Filter::Money),
                datetime!(2026-12-25 06:40 UTC),
                Some(datetime!(2026-12-25 10:00 UTC)),
                true
            ),
            (
                "Karin",
                "Start with \"Late supplier orders\"?",
                Some(Filter::Start),
                datetime!(2026-12-25 07:10 UTC),
                Some(datetime!(2026-12-28 07:00 UTC)),
                false
            ),
        ]
    );
    // Nothing may run before the owner said yes.
    let states: Vec<String> = sqlx::query_scalar("select distinct state::text from app.actions")
        .fetch_all(work.connection())
        .await
        .unwrap();
    assert_eq!(states, ["waiting"]);
}

/// Everything the owner may read arrives as the file has it, only later.
#[tokio::test]
async fn the_example_questions_say_what_the_file_says() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let workspace = store.create_workspace("One").await.unwrap();
    let mut work = store.begin(workspace).await.unwrap();
    let later = Duration::hours(200);
    let now = NOW + later;
    assert!(example::add(&mut work, EXAMPLE, now).await.unwrap());
    let file: Value = serde_json::from_str(EXAMPLE).unwrap();
    let moment = |text: &Value| {
        let at = text.as_str()?;
        Some(OffsetDateTime::parse(at, &Rfc3339).unwrap() + later)
    };
    for one in inbox(&mut work, now, now).await.unwrap() {
        let written = file["questions"].as_array().unwrap();
        let written = written
            .iter()
            .find(|written| written["question"] == one.question.as_str())
            .unwrap();
        let (shown, proof) = question(&mut work, one.id, now).await.unwrap().unwrap();
        let why = match &written["whyMore"] {
            Value::Null => written["why"].as_str().unwrap().to_owned(),
            more => format!(
                "{} {}",
                written["why"].as_str().unwrap(),
                more.as_str().unwrap()
            ),
        };
        assert_eq!(shown.why, why);
        for (text, name) in [
            (&shown.recommendation, "recommendation"),
            (&shown.cost, "cost"),
            (&shown.yes, "yes"),
            (&shown.no, "no"),
            (&shown.if_no_answer, "ifNoAnswer"),
        ] {
            assert_eq!(written[name], text.as_str(), "{name}");
        }
        assert_eq!(written["lastTime"].as_str(), shown.last_time.as_deref());
        assert_eq!(written["always"]["text"].as_str(), shown.always.as_deref());
        let plan: Vec<_> = shown
            .plan
            .iter()
            .map(|step| json!({ "text": step.text, "who": step.who }))
            .collect();
        assert_eq!(written["plan"], json!(plan));
        let written_proof = written["proof"].as_array().map_or(&[][..], Vec::as_slice);
        assert_eq!(proof.len(), written_proof.len());
        for (proof, written) in proof.iter().zip(written_proof) {
            assert_eq!(written["label"], proof.label.as_str());
            assert_eq!(written["url"], proof.url.as_str());
            assert_eq!(moment(&written["updatedAt"]), Some(proof.fetched_at));
        }
        // What is said after the answer, when the yes starts, and the kind of thing it is about.
        let (yes_short, yes_text, no_short, no_text, starts_at, class): (
            String,
            String,
            String,
            String,
            Option<OffsetDateTime>,
            String,
        ) = sqlx::query_as(
            "select q.yes_short, q.yes_text, q.no_short, q.no_text, q.starts_at, a.class
               from app.questions q join app.actions a on a.id = q.action_id
              where q.id = $1",
        )
        .bind(Uuid::from(one.id))
        .fetch_one(work.connection())
        .await
        .unwrap();
        assert_eq!(
            written["afterYes"],
            json!({ "short": yes_short, "text": yes_text })
        );
        assert_eq!(
            written["afterNo"],
            json!({ "short": no_short, "text": no_text })
        );
        assert_eq!(moment(&written["startsAt"]), starts_at);
        let known = match written["kind"].as_str().unwrap() {
            "Budget" => "money",
            "Price" => "message",
            "SignIn" => "secret_change",
            _ => "other",
        };
        assert_eq!(class, known);
        // How far a yes reaches. The words promise it, so the numbers have to agree.
        let (cost, reversible, scope, up_to): (i64, bool, Option<String>, Option<i64>) =
            sqlx::query_as(
                "select a.cost_cents, a.reversible, q.always_scope, q.always_up_to_cents
                   from app.questions q join app.actions a on a.id = q.action_id
                  where q.id = $1",
            )
            .bind(Uuid::from(one.id))
            .fetch_one(work.connection())
            .await
            .unwrap();
        assert_eq!(written["costCents"], cost);
        assert!(!reversible, "nothing can take back what no service does");
        assert_eq!(written["always"]["upToCents"].as_i64(), up_to);
        assert_eq!(scope.as_deref(), up_to.map(|_| "agent"));
    }
}

/// Two starts at the same moment, or a business the owner adds meanwhile.
#[tokio::test]
async fn nothing_is_added_beside_the_example_data_while_it_loads() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let workspace = store.create_workspace("One").await.unwrap();
    let mut first = store.begin(workspace).await.unwrap();
    assert!(example::add(&mut first, EXAMPLE, NOW).await.unwrap());

    let mut second = store.begin(workspace).await.unwrap();
    let waiting = tokio::spawn(async move { example::add(&mut second, EXAMPLE, NOW).await });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(!waiting.is_finished());
    first.commit().await.unwrap();
    assert!(!waiting.await.unwrap().unwrap());

    let mut work = store.begin(workspace).await.unwrap();
    assert_eq!(records::businesses(&mut work).await.unwrap().len(), 11);
}

#[tokio::test]
async fn data_that_makes_no_sense_is_refused() {
    let database = TestDatabase::new().await;
    let store = database.store();
    let workspace = store.create_workspace("One").await.unwrap();
    let mut work = store.begin(workspace).await.unwrap();
    let result = example::add(&mut work, "{}", NOW).await;
    assert!(matches!(result, Err(Error::Unreadable(_))));
    let nobody = r#"{"day":"2026-12-25T10:15:00+02:00","industries":[],"businesses":[],"questions":[],"teams":[
        {"name":"Ads","business":"Nothing","budgetCents":0,"agents":[]}]}"#;
    let result = example::add(&mut work, nobody, NOW).await;
    assert!(matches!(result, Err(Error::Unknown(name)) if name == "Nothing"));
}
