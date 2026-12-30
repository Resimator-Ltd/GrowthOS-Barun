//! Asking an agent, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one ask_screen` finds them.
mod ask_screen {
    use growthos_domain::{Clock, WorkspaceId};
    use growthos_runtime::asking::ANSWER;
    use growthos_runtime::example;
    use growthos_store::{Work, jobs};
    use serde_json::{Value, json};
    use time::Duration;
    use uuid::Uuid;

    use super::common::{Answer, Running, Stream};

    const NOBODY: &str = "00000000-0000-7000-8000-000000000000";

    struct Desk {
        app: Running,
        cookie: String,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            let desk = Self { app, cookie };
            let mut work = desk.begin().await;
            let file = include_str!("../../../seed/example.json");
            let now = desk.app.clock.now();
            assert!(example::add(&mut work, file, now).await.unwrap());
            work.commit().await.unwrap();
            desk
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn send(&self, method: &str, path: &str, body: &str) -> Answer {
            let path = format!("/api/v1{path}");
            self.app.ask(method, &path, &self.cookie, body).await
        }

        async fn ask(&self, text: &str, to: Value, after: Value) -> Answer {
            let body = json!({ "text": text, "to": to, "after": after }).to_string();
            self.send("POST", "/ask", &body).await
        }

        async fn asked(&self, text: &str, after: Value) -> String {
            let answer = self.ask(text, Value::Null, after).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body["id"].as_str().unwrap().to_owned()
        }

        async fn page(&self) -> Value {
            let answer = self.send("GET", "/ask", "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn talk(&self, id: &str) -> Value {
            let answer = self.send("GET", &format!("/ask/{id}"), "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn agent(&self, name: &str) -> Uuid {
            let mut work = self.begin().await;
            sqlx::query_scalar("select id from app.agents where name = $1")
                .bind(name)
                .fetch_one(work.connection())
                .await
                .unwrap()
        }

        /// Writes what an agent found out, as the worker would.
        async fn found(
            &self,
            id: &str,
            agent: &str,
            state: &str,
            words: [Option<&str>; 2],
            sources: Value,
        ) {
            let agent = self.agent(agent).await;
            let step = json!([{ "agent": agent, "text": "Looking through the records of Growth OS", "at": "2026-12-25T10:16:00Z" }]);
            let mut work = self.begin().await;
            sqlx::query(
                "update app.answers set agent_id = $2, state = $3, steps = $4, text = $5, way = $6, sources = $7,
                        over_at = '2026-12-25T10:17:00Z' where id = $1",
            )
            .bind(id.parse::<Uuid>().unwrap())
            .bind(agent)
            .bind(state)
            .bind(step)
            .bind(words[0])
            .bind(words[1])
            .bind(sources)
            .execute(work.connection())
            .await
            .unwrap();
            work.commit().await.unwrap();
        }
    }

    #[tokio::test]
    async fn it_names_everybody_who_can_answer_and_what_was_asked_lately() {
        let desk = Desk::new().await;
        let page = desk.page().await;
        assert_eq!(page["chief"]["name"], "Victoria");
        assert_eq!(page["chief"]["about"], Value::Null);
        let others = page["others"].as_array().unwrap();
        assert!(others.iter().all(|one| one["name"] != "Victoria"));
        let maya = others.iter().find(|one| one["name"] == "Maya").unwrap();
        assert_eq!(
            (&maya["role"], &maya["about"]),
            (&json!("Manager"), &json!("Invoice check"))
        );
        // Those without a business come first.
        let is_sorted = others.is_sorted_by_key(|one| one["about"].as_str().map(ToOwned::to_owned));
        assert!(is_sorted, "{others:?}");
        assert_eq!(page["lately"], json!([]));

        for number in 1..=6 {
            desk.asked(&format!("Question {number}?"), Value::Null)
                .await;
            desk.app.clock.pass(Duration::minutes(1));
        }
        let lately = desk.page().await["lately"].clone();
        let texts: Vec<_> = lately
            .as_array()
            .unwrap()
            .iter()
            .map(|one| one["question"].clone())
            .collect();
        assert_eq!(
            texts,
            [
                "Question 6?",
                "Question 5?",
                "Question 4?",
                "Question 3?",
                "Question 2?"
            ]
        );
        assert_eq!(lately[4]["askedAt"], "2026-12-25T10:16:00Z");
    }

    #[tokio::test]
    async fn without_a_chief_the_page_says_so() {
        let desk = Desk::new().await;
        let mut work = desk.begin().await;
        sqlx::query("update app.agents set role = 'Adviser' where name = 'Victoria'")
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        let page = desk.page().await;
        assert_eq!(page["chief"], Value::Null);
        let others = page["others"].as_array().unwrap();
        assert!(others.iter().any(|one| one["name"] == "Victoria"));
    }

    #[tokio::test]
    async fn a_question_goes_to_a_worker_and_the_page_hears_of_it() {
        let desk = Desk::new().await;
        let maya = desk.agent("Maya").await;
        let asked = desk
            .ask("  Why is Table notes late? ", json!(maya), Value::Null)
            .await;
        assert_eq!(asked.status, 200, "{}", asked.body);
        let id = asked.body["id"].clone();
        assert_eq!(
            asked.body,
            json!({
                "id": id,
                "state": "looking",
                "to": maya,
                "lines": [{
                    "who": null, "kind": "question", "text": "Why is Table notes late?",
                    "at": "2026-12-25T10:15:00Z",
                }],
                "task": null,
                "sources": [],
            })
        );
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;
        let store = desk.app.database.store();
        let now = desk.app.clock.now();
        let job = jobs::take_one(store, WorkspaceId::FIRST, jobs::Which::Only(ANSWER), now);
        let job = job.await.unwrap().unwrap();
        assert_eq!(json!(job.subject), id);
        let mut work = desk.begin().await;
        let event = growthos_store::events::Event::TalkLine(job.subject.into());
        growthos_store::events::tell(&mut work, event)
            .await
            .unwrap();
        work.commit().await.unwrap();
        let told = ("talk.line".to_owned(), json!({ "id": id }));
        assert_eq!(stream.event().await, Some(told));
    }

    #[tokio::test]
    async fn r16_an_answer_names_who_found_it_how_and_where() {
        let desk = Desk::new().await;
        let id = desk
            .asked("Which ads brought customers?", Value::Null)
            .await;
        let ads = json!({ "label": "Google Ads, December.", "url": "https://ads.example", "at": "2026-12-25T07:40:00Z" });
        let stripe = json!({ "label": "Stripe", "url": null, "at": "2026-12-25T08:02:00Z" });
        let words = [Some("Search ads brought 4."), None];
        desk.found(&id, "Clara", "answered", words, json!([ads, stripe]))
            .await;
        let talk = desk.talk(&id).await;
        assert_eq!(talk["state"], "answered");
        let clara = json!({ "name": "Clara", "role": "Ads manager", "face": talk["lines"][1]["who"]["face"] });
        assert_eq!(
            talk["lines"].as_array().unwrap()[1..],
            [
                json!({ "who": clara, "kind": "step", "text": "Looking through the records of Growth OS", "at": "2026-12-25T10:16:00Z" }),
                json!({ "who": clara, "kind": "answer", "text": "Search ads brought 4.", "at": "2026-12-25T10:17:00Z" }),
            ]
        );
        let ads = json!({ "label": "Google Ads, December", "url": "https://ads.example", "updatedAt": "2026-12-25T07:40:00Z" });
        let was_stripe =
            json!({ "label": "Stripe", "url": null, "updatedAt": "2026-12-25T08:02:00Z" });
        assert_eq!(talk["sources"], json!([ads, was_stripe]));

        // Asking more shows what was said before, and each source once, those of the last answer first.
        let more = desk.asked("Show it per week", json!(id)).await;
        let new = json!({ "label": "Stripe, December", "url": null, "at": "2026-12-25T08:02:00Z" });
        let words = [Some("4 in the first."), None];
        desk.found(&more, "Clara", "answered", words, json!([new, stripe]))
            .await;
        let talk = desk.talk(&more).await;
        let texts: Vec<_> = talk["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| &line["text"])
            .collect();
        assert_eq!(
            (texts[0], texts[2], texts[3]),
            (
                &json!("Which ads brought customers?"),
                &json!("Search ads brought 4."),
                &json!("Show it per week")
            )
        );
        let labels: Vec<_> = talk["sources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| &one["label"])
            .collect();
        assert_eq!(
            labels,
            ["Stripe, December", "Stripe", "Google Ads, December"]
        );
        // The first one alone knows nothing of what came later.
        assert_eq!(desk.talk(&id).await["lines"].as_array().unwrap().len(), 3);
    }

    #[tokio::test]
    async fn r16_whoever_does_not_know_says_how_to_find_out() {
        let desk = Desk::new().await;
        let id = desk
            .asked("How many also use a competitor?", Value::Null)
            .await;
        let words = [
            Some("Nobody here knows."),
            Some("Ask the next ten customers."),
        ];
        desk.found(&id, "Victoria", "unknown", words, json!([]))
            .await;
        let talk = desk.talk(&id).await;
        assert_eq!(talk["state"], "unknown");
        let said: Vec<_> = talk["lines"].as_array().unwrap()[2..]
            .iter()
            .map(|line| (&line["kind"], &line["text"]))
            .collect();
        let answer = json!("answer");
        assert_eq!(
            said,
            [
                (&answer, &json!("Nobody here knows.")),
                (&answer, &json!("Ask the next ten customers."))
            ]
        );

        let id = desk.asked("And now?", Value::Null).await;
        desk.found(
            &id,
            "Victoria",
            "failed",
            [Some("No AI model is set for this work."), None],
            json!([]),
        )
        .await;
        let talk = desk.talk(&id).await;
        assert_eq!(
            (&talk["state"], &talk["lines"][2]["kind"]),
            (&json!("failed"), &json!("failure"))
        );
    }

    #[tokio::test]
    async fn a_question_that_failed_is_no_part_of_the_talk_when_it_is_asked_again() {
        let desk = Desk::new().await;
        let first = desk.asked("Which ads work?", Value::Null).await;
        let words = [Some("Search ads."), None];
        desk.found(&first, "Clara", "answered", words, json!([]))
            .await;
        let second = desk.asked("Why?", json!(first)).await;
        let words = [Some("The AI models gave no answer."), None];
        desk.found(&second, "Clara", "failed", words, json!([]))
            .await;
        let third = desk.asked("Why?", json!(second)).await;
        let talk = desk.talk(&third).await;
        let texts: Vec<_> = talk["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|line| &line["text"])
            .collect();
        let step = "Looking through the records of Growth OS";
        assert_eq!(texts, ["Which ads work?", step, "Search ads.", "Why?"]);
    }

    #[tokio::test]
    async fn a_long_talk_shows_its_last_questions() {
        let desk = Desk::new().await;
        let mut last = Value::Null;
        for number in 1..=21 {
            last = json!(desk.asked(&format!("Question {number}?"), last).await);
        }
        let talk = desk.talk(last.as_str().unwrap()).await;
        let lines = talk["lines"].as_array().unwrap();
        assert_eq!(lines.len(), 20);
        assert_eq!(
            (&lines[0]["text"], &lines[19]["text"]),
            (&json!("Question 2?"), &json!("Question 21?"))
        );
    }

    #[tokio::test]
    async fn what_cannot_be_asked_is_refused_and_nothing_is_kept() {
        let desk = Desk::new().await;
        let long = "a".repeat(2_001);
        for text in ["", "  ", "?!", "a\0b", &long] {
            let answer = desk.ask(text, Value::Null, Value::Null).await;
            assert_eq!(
                (answer.status, &answer.body["type"]),
                (400, &json!("unreadable-request")),
                "{text}"
            );
        }
        assert_eq!(
            desk.ask("Who?", json!(NOBODY), Value::Null).await.status,
            404
        );
        assert_eq!(
            desk.ask("Who?", Value::Null, json!(NOBODY)).await.status,
            404
        );
        assert_eq!(
            desk.send("GET", &format!("/ask/{NOBODY}"), "").await.status,
            404
        );
        assert_eq!(desk.page().await["lately"], json!([]));
        let longest = "a".repeat(2_000);
        assert_eq!(
            desk.ask(&longest, Value::Null, Value::Null).await.status,
            200
        );
    }

    #[tokio::test]
    async fn a_stranger_sees_nothing_and_asks_nothing() {
        let desk = Desk::new().await;
        let id = desk.asked("What needs me?", Value::Null).await;
        let body = r#"{"text":"Who?","to":null,"after":null}"#;
        for (method, path, body) in [
            ("GET", "/api/v1/ask".to_owned(), ""),
            ("POST", "/api/v1/ask".to_owned(), body),
            ("GET", format!("/api/v1/ask/{id}"), ""),
        ] {
            let answer = desk.app.ask(method, &path, "", body).await;
            assert_eq!(answer.status, 401, "{method} {path}");
        }
        assert_eq!(desk.page().await["lately"].as_array().unwrap().len(), 1);
    }

    impl Desk {
        async fn make_task(&self, from: &str) -> Answer {
            self.send("POST", &format!("/ask/{from}/task"), "").await
        }

        async fn an_answer(&self) -> String {
            let id = self.asked("Which ads work?", Value::Null).await;
            let words = [Some("Search ads."), None];
            self.found(&id, "Clara", "answered", words, json!([])).await;
            id
        }

        /// Writes the end of the writing, as the worker would when nothing needs a yes.
        async fn wrote(&self, id: &str, state: &str, text: &str) {
            let mut work = self.begin().await;
            sqlx::query("update app.answers set agent_id = asked_agent_id, state = $2, text = $3, over_at = asked_at where id = $1")
                .bind(id.parse::<Uuid>().unwrap())
                .bind(state)
                .bind(text)
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }
    }

    #[tokio::test]
    async fn an_answer_is_turned_into_one_task() {
        let desk = Desk::new().await;
        let from = desk.an_answer().await;
        let talk = desk.make_task(&from).await;
        assert_eq!(talk.status, 200, "{}", talk.body);
        let clara = json!({ "name": "Clara", "role": "Ads manager", "face": talk.body["task"]["who"]["face"] });
        assert_eq!(talk.body["state"], "looking");
        // Nobody was chosen, and the owner asks whoever knows best again.
        assert_eq!(talk.body["to"], Value::Null);
        assert_eq!(
            talk.body["task"],
            json!({ "from": from, "who": clara, "state": "writing", "title": null, "needs": [], "question": null, "task": null })
        );
        let texts = |talk: &Value| -> Vec<String> {
            let lines = talk["lines"].as_array().unwrap();
            lines
                .iter()
                .map(|line| line["kind"].as_str().unwrap().to_owned())
                .collect()
        };
        assert_eq!(texts(&talk.body), ["question", "step", "answer"]);

        // A second press is the same task. It has one job, and is not among what was asked.
        let id = talk.body["id"].as_str().unwrap().to_owned();
        assert_eq!(desk.make_task(&from).await.body["id"], json!(id));
        let mut work = desk.begin().await;
        let jobs: i64 =
            sqlx::query_scalar("select count(*) from app.jobs where kind = $1 and subject_id = $2")
                .bind(ANSWER)
                .bind(id.parse::<Uuid>().unwrap())
                .fetch_one(work.connection())
                .await
                .unwrap();
        assert_eq!(jobs, 1);
        drop(work);
        assert_eq!(desk.page().await["lately"].as_array().unwrap().len(), 1);

        // Nothing came of it, so the next press is another try.
        desk.wrote(&id, "failed", "The AI models gave no answer.")
            .await;
        let talk = desk.talk(&id).await;
        assert_eq!(
            (&talk["state"], &talk["task"]["state"]),
            (&json!("failed"), &json!("failed"))
        );
        assert_eq!(texts(&talk), ["question", "step", "answer", "failure"]);
        let again = desk.make_task(&from).await.body;
        assert_ne!(again["id"], json!(id));

        let id = again["id"].as_str().unwrap();
        desk.wrote(id, "answered", "Stop the ads.").await;
        let talk = desk.talk(id).await;
        assert_eq!(texts(&talk), ["question", "step", "answer", "task"]);
        assert_eq!(talk["task"]["title"], "Stop the ads");
        // It did not start, so the same answer can be turned into another one.
        assert_eq!(talk["task"]["state"], "over");
        let other = desk.make_task(&from).await.body;
        assert_ne!(other["id"], talk["id"]);
        assert_eq!(other["task"]["state"], "writing");
        // The talk goes on, and what was said about the task stays in it.
        let more = desk.asked("Why?", json!(id)).await;
        let talk = desk.talk(&more).await;
        assert_eq!(
            texts(&talk),
            ["question", "step", "answer", "task", "question"]
        );
        assert_eq!(talk["task"], Value::Null);

        // The one that was left starts after all, because the owner took the "no" back. The next press leads to
        // it, although nothing came of the last one.
        desk.wrote(other["id"].as_str().unwrap(), "failed", "Nobody could.")
            .await;
        let mut work = desk.begin().await;
        sqlx::query(
            "insert into app.tasks (id, agent_id, title, why, started_at, kind, currency, checker_id, answer_id)
             select $1, asked_agent_id, 'Stop the ads', 'They bring nobody', asked_at, 'ads', 'EUR',
                    (select id from app.agents where id <> asked_agent_id limit 1), id
               from app.answers where id = $2",
        )
        .bind(Uuid::now_v7())
        .bind(id.parse::<Uuid>().unwrap())
        .execute(work.connection())
        .await
        .unwrap();
        work.commit().await.unwrap();
        let talk = desk.make_task(&from).await.body;
        assert_eq!(
            (&talk["id"], &talk["task"]["state"]),
            (&json!(id), &json!("started"))
        );
    }

    /// Two windows are open on the same answer.
    #[tokio::test]
    async fn pressed_twice_at_once_it_is_one_task() {
        let desk = Desk::new().await;
        for _ in 0..5 {
            let from = desk.an_answer().await;
            let (one, two, three, four) = tokio::join!(
                desk.make_task(&from),
                desk.make_task(&from),
                desk.make_task(&from),
                desk.make_task(&from)
            );
            for other in [two, three, four] {
                assert_eq!((one.status, other.status), (200, 200));
                assert_eq!(one.body["id"], other.body["id"]);
            }
        }
    }

    #[tokio::test]
    async fn only_an_answer_becomes_a_task() {
        let desk = Desk::new().await;
        let looking = desk.asked("Which ads work?", Value::Null).await;
        assert_eq!(desk.make_task(&looking).await.status, 404);
        desk.found(&looking, "Clara", "failed", [Some("No."), None], json!([]))
            .await;
        assert_eq!(desk.make_task(&looking).await.status, 404);
        assert_eq!(desk.make_task(NOBODY).await.status, 404);
        let from = desk.an_answer().await;
        let task = desk.make_task(&from).await.body["id"]
            .as_str()
            .unwrap()
            .to_owned();
        desk.wrote(&task, "answered", "Stop the ads").await;
        assert_eq!(desk.make_task(&task).await.status, 404);
        let unknown = desk.asked("How many?", Value::Null).await;
        let words = [Some("Nobody knows."), Some("Sofia could ask them.")];
        desk.found(&unknown, "Victoria", "unknown", words, json!([]))
            .await;
        assert_eq!(desk.make_task(&unknown).await.status, 200);
        let path = format!("/api/v1/ask/{unknown}/task");
        assert_eq!(desk.app.ask("POST", &path, "", "").await.status, 401);
    }
}
