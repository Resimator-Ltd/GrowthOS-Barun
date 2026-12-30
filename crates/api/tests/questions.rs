//! The questions over HTTP: the inbox, one question, the answer and Undo.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one questions_api` finds them.
mod questions_api {
    use growthos_domain::gate::{Act, MoneyAct, Permission};
    use growthos_domain::{BusinessId, Clock, Currency, Money, QuestionId, WorkspaceId};
    use growthos_gate::{
        self as gate, Action, Always, AlwaysFor, Deadline, Decided, Filter, NewQuestion, NoAnswer,
        Outcome, Proof, Proposer, Step,
    };
    use growthos_runtime::asking;
    use growthos_runtime::records::{
        self, Health, NewAgent, NewBusiness, NewTeam, Running as Runs, Stage,
    };
    use growthos_store::Work;
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};
    use sqlx::AssertSqlSafe;
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    use super::common::{Answer, Running, Stream};

    /// 12:15 in Helsinki.
    const NOW: OffsetDateTime = datetime!(2026-12-25 10:15 UTC);

    /// Raises a budget.
    #[derive(Clone, Serialize, Deserialize)]
    struct Raise {
        budget: Uuid,
    }

    impl Action for Raise {
        const KIND: &'static str = "raise";
        const REVERSIBLE: bool = false;
        fn act(&self) -> Act {
            Act::Money(MoneyAct::RaiseBudget {
                budget: self.budget.into(),
            })
        }
        fn cost(&self) -> Money {
            eur(15_000)
        }
    }

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    const fn question() -> NewQuestion<'static> {
        NewQuestion {
            question: "Raise the ad budget from €450 to €600?",
            recommendation: "Raise search ads from €450 to €600 a month.",
            why: "Search ads brought 4 of the last 6 customers.",
            cost: "€150 more a month.",
            yes: "Raise to €600",
            no: "Keep €450",
            after_yes: Decided {
                short: "Ad budget raised to €600",
                text: "Ad budget raised to €600.",
            },
            after_no: Decided {
                short: "Ad budget stays at €450",
                text: "The ad budget stays at €450. Clara asks again on Monday.",
            },
            no_answer: NoAnswer {
                text: "Clara keeps €450 and asks again on Monday.",
                then: None,
            },
            deadline: Deadline::None,
            starts_at: None,
            filter: Some(Filter::Money),
            plan: &[
                Step {
                    text: "Move €150 to search ads",
                    who: "Clara",
                },
                Step {
                    text: "Report customers and cost",
                    who: "Clara, Friday 1 January",
                },
            ],
            proof: &[Proof {
                label: "Google Ads",
                url: "https://ads.example/1",
                fetched_at: datetime!(2026-12-25 09:40 UTC),
            }],
            last_time: Some("On 3 December you raised it from €300 to €450."),
            always: None,
        }
    }

    /// The api with a signed in owner.
    struct Desk {
        app: Running,
        cookie: String,
    }

    impl Desk {
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            Self { app, cookie }
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        /// An agent of a business, or of a team without one.
        async fn agent(&self, name: &str, business: Option<BusinessId>, team: &str) -> Proposer {
            let mut work = self.begin().await;
            let new = NewTeam {
                business,
                name: team,
                note: business.is_none().then_some("Pains and ideas"),
                health: None,
                budget: eur(0),
            };
            let team = records::add_team(&mut work, new).await.unwrap();
            let new = NewAgent {
                team,
                name,
                role: "Ads manager",
                permission: Permission::Ask,
                reports_to: None,
                checker: None,
                monthly_limit: eur(0),
            };
            let agent = records::add_agent(&mut work, new, NOW).await.unwrap();
            work.commit().await.unwrap();
            Proposer {
                agent,
                team,
                role: "Ads manager".to_owned(),
                business,
                permission: Permission::Ask,
            }
        }

        async fn business(&self, name: &str, industry: Option<&str>) -> BusinessId {
            let mut work = self.begin().await;
            let industry = match industry {
                Some(name) => Some(records::add_industry(&mut work, name).await.unwrap()),
                None => None,
            };
            let new = NewBusiness {
                industry,
                name,
                stage: Stage::Selling,
                running: Runs::Fully,
                health: Some(Health::Good),
            };
            let id = records::add_business(&mut work, new).await.unwrap();
            work.commit().await.unwrap();
            id
        }

        /// What the page finds a business by.
        async fn id_of(&self, business: &str) -> Uuid {
            let mut work = self.begin().await;
            sqlx::query_scalar("select id from app.businesses where name = $1")
                .bind(business)
                .fetch_one(work.connection())
                .await
                .unwrap()
        }

        async fn clara(&self) -> Proposer {
            let invoices = self.business("Invoice check", Some("Finance tech")).await;
            self.agent("Clara", Some(invoices), "Marketing").await
        }

        async fn asked(&self, who: &Proposer, at: OffsetDateTime, asks: &NewQuestion<'_>) -> Uuid {
            let mut work = self.begin().await;
            let key = Uuid::now_v7();
            let raise = Raise { budget: key };
            let asked =
                gate::propose(&mut work, who, &raise, &key.to_string(), Some(asks), at).await;
            work.commit().await.unwrap();
            let Ok(Outcome::Asked(_, question)) = asked else {
                panic!("it was not asked")
            };
            question.into()
        }

        async fn inbox(&self) -> Value {
            let answer = self
                .app
                .ask("GET", "/api/v1/questions", &self.cookie, "")
                .await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        async fn one(&self, id: Uuid) -> Answer {
            let path = format!("/api/v1/questions/{id}");
            self.app.ask("GET", &path, &self.cookie, "").await
        }

        async fn say(&self, id: Uuid, body: &str) -> Answer {
            let path = format!("/api/v1/questions/{id}/answer");
            self.app.ask("POST", &path, &self.cookie, body).await
        }

        async fn undo(&self, id: Uuid) -> Answer {
            let path = format!("/api/v1/questions/{id}/undo");
            self.app.ask("POST", &path, &self.cookie, "").await
        }

        /// What the worker would write down about the action of this question.
        async fn action_is(&self, id: Uuid, set: &str) {
            let mut work = self.begin().await;
            sqlx::query(AssertSqlSafe(format!(
                "update app.actions set {set}
                  where id = (select action_id from app.questions where id = $1)"
            )))
            .bind(id)
            .execute(work.connection())
            .await
            .unwrap();
            work.commit().await.unwrap();
        }

        /// How far the reversal of an undone action is.
        async fn reversal_is(&self, id: Uuid, state: &str) {
            let mut work = self.begin().await;
            let action: Uuid =
                sqlx::query_scalar("select action_id from app.questions where id = $1")
                    .bind(id)
                    .fetch_one(work.connection())
                    .await
                    .unwrap();
            sqlx::query(
                "insert into app.actions (id, agent_id, team_id, role, business_id, class, kind,
                                          payload, budget_id, moved_cents, cost_cents, currency,
                                          reversible, idempotency_key, state, run_after, ran_at,
                                          reverses_action_id, reverses_approval_id)
                 select $2, a.agent_id, a.team_id, a.role, a.business_id, a.class, a.kind,
                        a.payload, a.budget_id, a.moved_cents, 0, a.currency, false, $2::text,
                        'approved', $3, $3, a.id,
                        (select p.id from app.approvals p where p.action_id = a.id limit 1)
                   from app.actions a
                  where a.id = $1
                    and not exists (select from app.actions r where r.reverses_action_id = a.id)",
            )
            .bind(action)
            .bind(Uuid::now_v7())
            .bind(NOW)
            .execute(work.connection())
            .await
            .unwrap();
            sqlx::query("update app.actions set state = $2 where reverses_action_id = $1")
                .bind(action)
                .bind(state)
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }
    }

    const YES: &str = r#"{"choice":"yes"}"#;
    const NO: &str = r#"{"choice":"no"}"#;

    fn ids(list: &Value) -> Vec<Uuid> {
        let list = list.as_array().unwrap().iter();
        list.map(|one| one["id"].as_str().unwrap().parse().unwrap())
            .collect()
    }

    #[tokio::test]
    async fn only_the_owner_reads_and_answers() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        for (method, path) in [
            ("GET", "/api/v1/questions".to_owned()),
            ("GET", format!("/api/v1/questions/{id}")),
            ("POST", format!("/api/v1/questions/{id}/answer")),
            ("POST", format!("/api/v1/questions/{id}/undo")),
        ] {
            let answer = desk.app.ask(method, &path, "", YES).await;
            assert_eq!(answer.status, 401, "{method} {path}");
        }
        assert_eq!(ids(&desk.inbox().await["open"]), [id]);
    }

    #[tokio::test]
    async fn r06_an_open_question_has_everything_to_decide_it() {
        let desk = Desk::new().await;
        assert_eq!(
            desk.inbox().await,
            json!({ "open": [], "expired": [], "answeredToday": [], "rules": 0 })
        );
        let clara = desk.clara().await;
        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::hours(2));
        let id = desk.asked(&clara, NOW, &asks).await;
        let about = json!({
            "business": desk.id_of("Invoice check").await, "name": "Invoice check",
            "note": "Finance tech", "health": "Good",
        });
        let agent = json!({ "name": "Clara", "role": "Ads manager", "face": null });
        assert_eq!(
            desk.inbox().await["open"],
            json!([{
                "id": id,
                "filter": "money",
                "about": about,
                "agent": agent,
                "question": asks.question,
                "why": asks.why,
                "yes": "Raise to €600",
                "no": "Keep €450",
                "askedAt": "2026-12-25T10:15:00Z",
                "expiresAt": "2026-12-25T12:15:00Z",
                "ifNoAnswer": "Clara keeps €450 and asks again on Monday.",
                "earlier": null,
            }])
        );
        let one = desk.one(id).await;
        assert_eq!(one.status, 200, "{}", one.body);
        assert_eq!(
            one.body,
            json!({
                "id": id,
                "about": about,
                "agent": agent,
                "question": asks.question,
                "recommendation": asks.recommendation,
                "yes": "Raise to €600",
                "no": "Keep €450",
                "why": asks.why,
                "cost": asks.cost,
                "ifNoAnswer": "Clara keeps €450 and asks again on Monday.",
                "askedAt": "2026-12-25T10:15:00Z",
                "expiresAt": "2026-12-25T12:15:00Z",
                "proof": [{
                    "label": "Google Ads",
                    "url": "https://ads.example/1",
                    "updatedAt": "2026-12-25T09:40:00Z",
                }],
                "plan": [
                    { "text": "Move €150 to search ads", "who": "Clara", "state": "next" },
                    {
                        "text": "Report customers and cost",
                        "who": "Clara, Friday 1 January",
                        "state": "next",
                    },
                ],
                "lastTime": "On 3 December you raised it from €300 to €450.",
                "always": null,
                "answered": null,
                "expired": null,
            })
        );
        assert_eq!(desk.one(Uuid::now_v7()).await.status, 404);
        // Neither is an id that was cut off or mistyped.
        for id in ["abc", "%ff"] {
            for (method, rest) in [("GET", ""), ("POST", "/answer"), ("POST", "/undo")] {
                let path = format!("/api/v1/questions/{id}{rest}");
                let answer = desk.app.ask(method, &path, &desk.cookie, YES).await;
                assert_eq!(answer.status, 404, "{method} {path}");
                assert_eq!(answer.body["type"], "not-found", "{method} {path}");
            }
        }
    }

    /// "No deadline" first, then the shortest time, then the oldest. One business stands together.
    #[tokio::test]
    async fn open_questions_come_in_the_order_of_the_page() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let john = desk.business("Shift swap", None).await;
        let john = desk.agent("John", Some(john), "Shift swap").await;
        let karin = desk.agent("Karin", None, "Idea factory").await;
        let diego = desk.agent("Diego", None, "Trading").await;
        let ask = async |who, hours: i64, minutes_ago: i64| {
            let mut asks = question();
            if hours > 0 {
                asks.deadline = Deadline::At(NOW + Duration::hours(hours));
            }
            desk.asked(who, NOW - Duration::minutes(minutes_ago), &asks)
                .await
        };
        let late = ask(&clara, 9, 1).await;
        let soon = ask(&karin, 2, 1).await;
        let open_end_new = ask(&john, 0, 1).await;
        let open_end_old = ask(&diego, 0, 5).await;
        let soon_older = ask(&clara, 2, 7).await;
        let open = desk.inbox().await["open"].clone();
        assert_eq!(
            ids(&open),
            [open_end_old, open_end_new, soon_older, late, soon]
        );
        assert_eq!(
            open[1]["about"],
            json!({
                "business": desk.id_of("Shift swap").await, "name": "Shift swap",
                "note": "Selling", "health": "Good",
            })
        );
        assert_eq!(
            open[4]["about"],
            json!({
                "business": null, "name": "Idea factory", "note": "Pains and ideas",
                "health": null,
            })
        );
    }

    #[tokio::test]
    async fn r08_an_answer_is_told_in_its_own_words_and_can_be_undone() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut asks = question();
        asks.starts_at = Some(datetime!(2026-12-25 11:00 UTC));
        let id = desk.asked(&clara, NOW, &asks).await;
        let said = desk.say(id, YES).await;
        assert_eq!(said.status, 200, "{}", said.body);
        let told = json!({
            "id": id,
            "about": {
                "business": desk.id_of("Invoice check").await, "name": "Invoice check", "note": "Finance tech",
                "health": "Good",
            },
            "short": "Ad budget raised to €600",
            "text": "Ad budget raised to €600. Clara starts at 13:00.",
            "answeredAt": "2026-12-25T10:15:00Z",
            "undoUntil": "2026-12-25T10:25:00Z",
        });
        assert_eq!(said.body, told);
        let inbox = desk.inbox().await;
        assert_eq!(inbox["open"], json!([]));
        assert_eq!(inbox["answeredToday"], json!([told]));
        let one = desk.one(id).await.body;
        assert_eq!(one["answered"]["choice"], "yes");
        assert_eq!(one["answered"]["always"], false);
        assert_eq!(one["answered"]["short"], told["short"]);

        let twice = desk.say(id, NO).await;
        assert_eq!(
            (twice.status, &twice.body["type"]),
            (409, &json!("already-answered"))
        );
        let undone = desk.undo(id).await;
        assert_eq!(undone.status, 200, "{}", undone.body);
        assert_eq!(ids(&undone.body["open"]), [id]);
        assert_eq!(undone.body["answeredToday"], json!([]));
        assert_eq!(desk.one(id).await.body["answered"], Value::Null);
        let twice = desk.undo(id).await;
        assert_eq!(
            (twice.status, &twice.body["type"]),
            (409, &json!("not-answered"))
        );

        let said = desk.say(id, NO).await;
        assert_eq!(said.body["short"], "Ad budget stays at €450");
        desk.app.clock.pass(Duration::minutes(10));
        let late = desk.undo(id).await;
        assert_eq!(
            (late.status, &late.body["type"]),
            (409, &json!("undo-over"))
        );
    }

    #[tokio::test]
    async fn r05_always_is_taken_only_with_a_yes_and_when_it_was_offered() {
        const ALWAYS: &str = r#"{"choice":"yes","always":true}"#;
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        for body in [
            ALWAYS,
            r#"{"choice":"no","always":true}"#,
            r#"{"choice":"perhaps"}"#,
            "{}",
        ] {
            assert_eq!(desk.say(id, body).await.status, 400, "{body}");
        }
        assert_eq!(ids(&desk.inbox().await["open"]), [id]);

        let budget = Uuid::now_v7();
        let mut asks = question();
        asks.always = Some(Always {
            text: "Let Clara move up to €150 a month without asking.",
            scope: AlwaysFor::Agent,
            moves: Some((budget.into(), eur(15_000))),
        });
        let mut work = desk.begin().await;
        let raise = Raise { budget };
        let asked = gate::propose(&mut work, &clara, &raise, "offer", Some(&asks), NOW).await;
        work.commit().await.unwrap();
        let Ok(Outcome::Asked(_, offered)) = asked else {
            panic!("it was not asked")
        };
        let offered = Uuid::from(offered);
        let one = desk.one(offered).await.body;
        assert_eq!(
            one["always"],
            "Let Clara move up to €150 a month without asking."
        );
        assert_eq!(desk.say(offered, ALWAYS).await.status, 200);
        assert_eq!(desk.one(offered).await.body["answered"]["always"], true);
        assert_eq!(desk.inbox().await["rules"], 1);
        assert_eq!(desk.undo(offered).await.body["rules"], 0);

        // A rule that ended in another way than by Undo.
        assert_eq!(desk.say(offered, ALWAYS).await.status, 200);
        let mut work = desk.begin().await;
        sqlx::query("update app.standing_rules set revoked_at = $1 where revoked_at is null")
            .bind(NOW)
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.one(offered).await.body["answered"]["always"], false);
    }

    #[tokio::test]
    async fn r07_a_question_that_ran_out_says_what_happens_with_no_answer() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::hours(2));
        let id = desk.asked(&clara, NOW, &asks).await;
        desk.app.clock.pass(Duration::hours(2));
        let text = "Clara (Ads manager) asked: \"Raise the ad budget from €450 to €600?\" \
                    With no answer, Clara keeps €450 and asks again on Monday.";
        let expired = json!([{
            "id": id,
            "about": {
                "business": desk.id_of("Invoice check").await, "name": "Invoice check", "note": "Finance tech",
                "health": "Good",
            },
            "expiredAt": "2026-12-25T12:15:00Z",
            "text": text,
            "earlier": null,
        }]);
        // Before the worker wrote it down, and after.
        for _ in 0..2 {
            let inbox = desk.inbox().await;
            assert_eq!(inbox["open"], json!([]));
            assert_eq!(inbox["expired"], expired);
            assert_eq!(
                desk.one(id).await.body["expired"],
                json!({ "at": "2026-12-25T12:15:00Z", "text": text })
            );
            let late = desk.say(id, YES).await;
            assert_eq!(
                (late.status, &late.body["type"]),
                (409, &json!("question-expired"))
            );
            let mut work = desk.begin().await;
            let question = QuestionId::from(id);
            let at = NOW + Duration::hours(2);
            let _ = gate::expire(&mut work, question, Permission::Ask, at).await;
            work.commit().await.unwrap();
        }
        // One that nobody wrote down leaves the inbox after a day too.
        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::hours(3));
        desk.asked(&clara, NOW, &asks).await;
        desk.app.clock.pass(Duration::hours(1));
        assert_eq!(desk.inbox().await["expired"].as_array().unwrap().len(), 2);
        desk.app.clock.pass(Duration::days(1));
        assert_eq!(desk.inbox().await["expired"], json!([]));
        assert!(desk.one(id).await.body["expired"].is_object());
    }

    /// The day of the owner, not the one of the server. An Undo outlives midnight.
    #[tokio::test]
    async fn answers_of_today_are_those_of_the_day_in_helsinki() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let first = desk.asked(&clara, NOW, &question()).await;
        let second = desk.asked(&clara, NOW, &question()).await;
        desk.say(first, NO).await;
        // 23:55 in Helsinki.
        desk.app.clock.pass(Duration::minutes(700));
        desk.say(second, NO).await;
        assert_eq!(
            ids(&desk.inbox().await["answeredToday"]),
            [second, first],
            "the newest first"
        );
        desk.app.clock.pass(Duration::minutes(5));
        assert_eq!(ids(&desk.inbox().await["answeredToday"]), [second]);
        desk.app
            .clock
            .pass(Duration::minutes(5) + Duration::MILLISECOND);
        assert_eq!(desk.inbox().await["answeredToday"], json!([]));
        // It is still told when asked for.
        assert_eq!(desk.one(first).await.body["answered"]["choice"], "no");
    }

    /// The words from before the answer are not repeated when they turned out to be untrue.
    #[tokio::test]
    async fn an_answer_says_what_really_became_of_it() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        desk.say(id, YES).await;
        let ran = "ran_at = now()";
        let done = "finished_at = now()";
        for (set, text, state) in [
            (
                format!("state = 'running', {ran}"),
                "Ad budget raised to €600.",
                "doing",
            ),
            (
                format!("state = 'done', {done}"),
                "Ad budget raised to €600.",
                "done",
            ),
            (
                "state = 'failed'".to_owned(),
                "You said yes, and it did not work.",
                "next",
            ),
            (
                "state = 'lost'".to_owned(),
                "You said yes, and it was started. Nobody knows",
                "next",
            ),
            (
                "state = 'refused'".to_owned(),
                "You said yes, and it was given up before it started.",
                "next",
            ),
        ] {
            desk.action_is(id, &set).await;
            let one = desk.one(id).await.body;
            let told = one["answered"]["text"].as_str().unwrap();
            assert!(told.starts_with(text), "{set}: {told}");
            assert_eq!(one["plan"][0]["state"], state, "{set}");
            assert_eq!(one["plan"][1]["state"], "next", "{set}");
            assert_eq!(
                desk.inbox().await["answeredToday"][0]["text"],
                one["answered"]["text"]
            );
        }
    }

    #[tokio::test]
    async fn an_answer_says_when_it_really_starts() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut asks = question();
        asks.starts_at = Some(datetime!(2026-12-27 22:30 UTC));
        let id = desk.asked(&clara, NOW, &asks).await;
        let said = desk.say(id, YES).await;
        assert_eq!(
            said.body["text"],
            "Ad budget raised to €600. Clara starts on Monday 28 December at 00:30."
        );
        desk.undo(id).await;
        // Later than the question said.
        desk.app.clock.pass(Duration::days(3));
        let said = desk.say(id, YES).await;
        assert!(
            said.body["text"]
                .as_str()
                .unwrap()
                .starts_with("Ad budget raised to €600. Clara starts at 12:"),
            "{}",
            said.body
        );
        // That time is over, and it did not start yet.
        desk.app.clock.pass(Duration::minutes(11));
        let one = desk.one(id).await.body;
        assert_eq!(one["answered"]["text"], "Ad budget raised to €600.");
        let said = desk.asked(&clara, NOW, &asks).await;
        assert_eq!(
            desk.say(said, NO).await.body["text"],
            "The ad budget stays at €450. Clara asks again on Monday."
        );
    }

    /// Done, undone, and not gone. Nobody may read that the budget is €450 again.
    #[tokio::test]
    async fn r08_an_undo_that_did_not_work_is_told() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::minutes(5));
        let id = desk.asked(&clara, NOW, &asks).await;
        desk.say(id, YES).await;
        let undone = desk.undo(id).await.body;
        assert_eq!(undone["open"][0]["earlier"], Value::Null);
        for (state, text) in [
            (
                "approved",
                "You said yes before and took it back. It is not taken back yet.",
            ),
            (
                "lost",
                "You said yes before and took it back. Nobody knows if that worked. Check it yourself.",
            ),
            (
                "failed",
                "You said yes before and took it back, but that did not work. It is still done.",
            ),
        ] {
            desk.reversal_is(id, state).await;
            assert_eq!(desk.inbox().await["open"][0]["earlier"], text);
            assert_eq!(desk.one(id).await.body["lastTime"], text);
            assert_eq!(desk.say(id, NO).await.body["text"], text);
            // Also what the Undo answers with.
            assert_eq!(desk.undo(id).await.body["open"][0]["earlier"], text);
        }
        // Undone after the deadline, it is not open any more. It says the same.
        desk.say(id, NO).await;
        desk.app.clock.pass(Duration::minutes(6));
        let undone = desk.undo(id).await.body;
        assert_eq!(undone["open"], json!([]));
        assert_eq!(
            undone["expired"][0]["earlier"],
            "You said yes before and took it back, but that did not work. It is still done."
        );
        let told = "Clara (Ads manager) asked: \"Raise the ad budget from €450 to €600?\" \
                    You said yes before and took it back, but that did not work. It is still done.";
        assert_eq!(undone["expired"][0]["text"], told);
        assert_eq!(desk.one(id).await.body["expired"]["text"], told);
        desk.reversal_is(id, "done").await;
        assert_eq!(desk.inbox().await["expired"][0]["earlier"], Value::Null);
    }

    /// Nothing says "undone" when it was not (R-08).
    #[tokio::test]
    async fn r08_undo_says_when_it_cannot_take_something_back() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        desk.say(id, YES).await;
        for (set, title) in [
            (
                "state = 'running', ran_at = now()",
                "This is being done right now",
            ),
            ("state = 'lost'", "Nobody knows if this was done"),
            ("state = 'done'", "This is done and cannot be taken back"),
        ] {
            desk.action_is(id, set).await;
            let answer = desk.undo(id).await;
            assert_eq!(answer.status, 409, "{set}");
            assert_eq!(answer.body["type"], "cannot-be-taken-back");
            assert_eq!(answer.body["title"], title);
            assert_eq!(ids(&desk.inbox().await["answeredToday"]), [id]);
        }
    }

    #[tokio::test]
    async fn r09_while_stopped_a_yes_is_refused_and_an_earlier_one_says_so() {
        const CONFIRM: &str = r#"{"confirm":true}"#;
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        let open = desk.asked(&clara, NOW, &question()).await;
        desk.say(id, YES).await;
        let stopped = desk
            .app
            .ask("POST", "/api/v1/stop-all", &desk.cookie, CONFIRM)
            .await;
        assert_eq!(stopped.status, 200);
        assert_eq!(
            desk.inbox().await["answeredToday"][0]["short"],
            "Stopped before it started"
        );
        let yes = desk.say(open, YES).await;
        assert_eq!(
            (yes.status, &yes.body["type"]),
            (409, &json!("agents-stopped"))
        );
        // Asked again after the start, with a new id.
        let team = Uuid::from(clara.team);
        let path = format!("/api/v1/teams/{team}/start");
        let stop = desk
            .app
            .ask("GET", "/api/v1/stop-all", &desk.cookie, "")
            .await;
        let start = json!({ "stoppedAt": stop.body["stoppedAt"] }).to_string();
        desk.app.ask("POST", &path, &desk.cookie, &start).await;
        let inbox = desk.inbox().await;
        assert_eq!(inbox["open"].as_array().unwrap().len(), 2);
        assert_eq!(inbox["answeredToday"], json!([]));
        assert_eq!(desk.one(id).await.status, 404);
    }

    #[tokio::test]
    async fn an_open_page_hears_when_a_question_opens_and_closes() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;

        let id = desk.asked(&clara, NOW, &question()).await;
        let created = Some(("question.created".to_owned(), json!({ "id": id })));
        let answered = Some(("question.answered".to_owned(), json!({ "id": id })));
        assert_eq!(stream.event().await, created);
        assert_eq!(desk.say(id, NO).await.status, 200);
        assert_eq!(stream.event().await, answered);
        // Open again.
        assert_eq!(desk.undo(id).await.status, 200);
        assert_eq!(stream.event().await, created);
        assert_eq!(desk.say(id, YES).await.status, 200);
        assert_eq!(stream.event().await, answered);
    }

    #[tokio::test]
    async fn an_open_page_hears_when_nobody_answered_in_time() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::hours(2));
        let id = desk.asked(&clara, NOW, &asks).await;
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;
        let mut work = desk.begin().await;
        let later = NOW + Duration::hours(3);
        gate::expire(&mut work, QuestionId::from(id), Permission::Ask, later)
            .await
            .unwrap();
        work.commit().await.unwrap();
        let answered = ("question.answered".to_owned(), json!({ "id": id }));
        assert_eq!(stream.event().await, Some(answered));
    }

    #[tokio::test]
    async fn what_was_not_saved_is_not_told() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut stream = Stream::open(desk.app.address, &desk.cookie).await;
        let mut work = desk.begin().await;
        let raise = Raise {
            budget: Uuid::now_v7(),
        };
        gate::propose(&mut work, &clara, &raise, "lost", Some(&question()), NOW)
            .await
            .unwrap();
        drop(work);
        let id = desk.asked(&clara, NOW, &question()).await;
        let created = ("question.created".to_owned(), json!({ "id": id }));
        assert_eq!(stream.event().await, Some(created));
    }

    impl Desk {
        async fn ask_back(&self, id: Uuid, text: &str) -> Answer {
            let path = format!("/api/v1/questions/{id}/ask");
            let body = json!({ "text": text }).to_string();
            self.app.ask("POST", &path, &self.cookie, &body).await
        }

        async fn said(&self, id: Uuid) -> Value {
            let path = format!("/api/v1/questions/{id}/ask");
            let answer = self.app.ask("GET", &path, &self.cookie, "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body["talk"].clone()
        }

        /// What came of the last question of the owner, as the worker writes it.
        async fn ends(&self, set: &str) {
            let mut work = self.begin().await;
            sqlx::query(AssertSqlSafe(format!(
                "update app.answers set {set}, over_at = '2026-12-25T10:17:00Z',
                        agent_id = asked_agent_id where state = 'looking'"
            )))
            .execute(work.connection())
            .await
            .unwrap();
            work.commit().await.unwrap();
        }
    }

    /// Asking first is no answer, and the question waits as it did.
    #[tokio::test]
    async fn ask_back_neither_answers_the_question_nor_moves_its_deadline() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::hours(2));
        let id = desk.asked(&clara, NOW, &asks).await;
        let before = desk.one(id).await.body;
        assert_eq!(desk.said(id).await, Value::Null);

        let answer = desk.ask_back(id, " Was it a lucky week? ").await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["state"], "looking");
        assert_eq!(answer.body["to"], json!(Uuid::from(clara.agent)));
        assert_eq!(answer.body["lines"][0]["text"], "Was it a lucky week?");
        assert_eq!(desk.said(id).await, answer.body);
        desk.ends("state = 'failed', text = 'No AI model is set for this work.'")
            .await;
        // Asked again, what failed is gone. Something else does not push it out.
        let again = desk.ask_back(id, "Was it a lucky week?").await.body;
        assert_eq!(again["lines"].as_array().unwrap().len(), 1);
        desk.ends("state = 'failed', text = 'No AI model is set for this work.'")
            .await;
        let more = desk.ask_back(id, "Was it?").await.body;
        assert_eq!(more["lines"].as_array().unwrap().len(), 3);
        desk.ends("state = 'answered', text = 'No.'").await;
        let more = desk.ask_back(id, "Are you sure?").await.body;
        let said: Vec<_> = more["lines"].as_array().unwrap().iter().collect();
        let said: Vec<_> = said.iter().map(|line| line["text"].as_str()).collect();
        let failure = Some("No AI model is set for this work.");
        assert_eq!(
            said,
            [
                Some("Was it a lucky week?"),
                failure,
                Some("Was it?"),
                Some("No."),
                Some("Are you sure?")
            ]
        );

        assert_eq!(desk.one(id).await.body, before);
        assert_eq!(ids(&desk.inbox().await["open"]), [id]);
        // It stands with the question, and not among what was asked on the page for that.
        let page = desk.app.ask("GET", "/api/v1/ask", &desk.cookie, "").await;
        assert_eq!(page.body["lately"], json!([]));
        let body = json!({ "text": "And?", "to": null, "after": more["id"] }).to_string();
        let other = desk
            .app
            .ask("POST", "/api/v1/ask", &desk.cookie, &body)
            .await;
        assert_eq!(other.status, 404);
    }

    /// Two windows ask at once. Both questions stand in the one talk.
    #[tokio::test]
    async fn ask_back_twice_at_once_loses_nothing() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        for _ in 0..5 {
            let id = desk.asked(&clara, NOW, &question()).await;
            let (one, other) = tokio::join!(desk.ask_back(id, "Why?"), desk.ask_back(id, "When?"));
            assert_eq!((one.status, other.status), (200, 200));
            assert_eq!(desk.said(id).await["lines"].as_array().unwrap().len(), 2);
        }
    }

    /// Whoever waited for the other one can carry an earlier time.
    #[tokio::test]
    async fn ask_back_shows_what_was_asked_last_whatever_its_time() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        assert_eq!(desk.ask_back(id, "Why?").await.status, 200);
        let mut work = desk.begin().await;
        let first = asking::hold_last_about(&mut work, id.into()).await.unwrap();
        let second = asking::New {
            question: "When?",
            asked: Some(clara.agent),
            after: first.map(|first| first.id),
            about: Some(id.into()),
        };
        let earlier = NOW - Duration::minutes(1);
        asking::ask(&mut work, second, earlier).await.unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.said(id).await["lines"][1]["text"], "When?");
    }

    #[tokio::test]
    async fn ask_back_is_over_when_the_question_is() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        for text in [String::new(), " ".to_owned(), "a".repeat(2_001)] {
            assert_eq!(desk.ask_back(id, &text).await.status, 400, "{text}");
        }
        assert_eq!(desk.ask_back(id, &"a".repeat(2_000)).await.status, 200);
        assert_eq!(desk.say(id, NO).await.status, 200);
        assert_eq!(desk.ask_back(id, "Why?").await.status, 409);
        // What was said can still be read.
        assert_eq!(desk.said(id).await["state"], "looking");
        assert_eq!(desk.undo(id).await.status, 200);
        assert_eq!(desk.ask_back(id, "Why?").await.status, 200);

        let mut asks = question();
        asks.deadline = Deadline::At(NOW + Duration::minutes(5));
        let late = desk.asked(&clara, NOW - Duration::hours(1), &asks).await;
        let mut work = desk.begin().await;
        sqlx::query("update app.questions set state = 'expired' where id = $1")
            .bind(late)
            .execute(work.connection())
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(desk.ask_back(late, "Why?").await.status, 409);
        let nobody = Uuid::now_v7();
        assert_eq!(desk.ask_back(nobody, "Why?").await.status, 404);
        let path = format!("/api/v1/questions/{nobody}/ask");
        let answer = desk.app.ask("GET", &path, &desk.cookie, "").await;
        assert_eq!(answer.status, 404);
    }

    #[tokio::test]
    async fn ask_back_is_for_the_owner_only() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let id = desk.asked(&clara, NOW, &question()).await;
        let path = format!("/api/v1/questions/{id}/ask");
        for method in ["GET", "POST"] {
            let answer = desk.app.ask(method, &path, "", r#"{"text":"Why?"}"#).await;
            assert_eq!(answer.status, 401, "{method}");
        }
        assert_eq!(desk.said(id).await, Value::Null);
    }

    /// What stands on the page of a business as the last decision: the newest answer about it that holds.
    #[tokio::test]
    async fn the_last_decision_is_the_newest_one_of_the_business_that_holds() {
        let desk = Desk::new().await;
        let clara = desk.clara().await;
        let business = clara.business.unwrap();
        let other = desk.business("Shift swap", None).await;
        let john = desk.agent("John", Some(other), "Shift swap").await;
        let decision = async || {
            let mut work = desk.begin().await;
            let now = desk.app.clock.now();
            let decision = gate::last_decision(&mut work, business, now).await.unwrap();
            decision.map(|answer| answer.short)
        };
        let answer = async |who: &Proposer, short: &'static str, body: &str| {
            desk.app.clock.pass(Duration::minutes(1));
            let decided = Decided {
                short,
                text: "It is decided.",
            };
            let asks = NewQuestion {
                after_yes: decided,
                after_no: decided,
                ..question()
            };
            let id = desk.asked(who, desk.app.clock.now(), &asks).await;
            assert_eq!(desk.say(id, body).await.status, 200);
            id
        };
        answer(&clara, "The first", NO).await;
        answer(&clara, "The second", NO).await;
        answer(&john, "Of another business", NO).await;
        assert_eq!(decision().await.as_deref(), Some("The second"));
        // However many were not done since, they hide none that holds.
        for _ in 0..21 {
            let id = answer(&clara, "Not done", YES).await;
            desk.action_is(id, "state = 'failed', ran_at = run_after")
                .await;
        }
        assert_eq!(decision().await.as_deref(), Some("The second"));
        let id = answer(&clara, "Done", YES).await;
        desk.action_is(id, "state = 'done', ran_at = run_after")
            .await;
        assert_eq!(decision().await.as_deref(), Some("Done"));
        // It was undone before, and nobody knows whether that worked.
        desk.reversal_is(id, "lost").await;
        assert_eq!(decision().await.as_deref(), Some("The second"));
    }
}
