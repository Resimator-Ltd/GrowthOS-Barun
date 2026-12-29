//! Which model does which work and what it costs, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one models_screen` finds them.
mod models_screen {
    use growthos_domain::{Clock, WorkspaceId};
    use growthos_runtime::example;
    use growthos_store::Work;
    use serde_json::{Value, json};
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    use super::common::{Answer, Running, ask};

    const KIND: &str = "ad copy";

    struct Desk {
        app: Running,
        cookie: String,
        clara: Uuid,
        large: Uuid,
        small: Uuid,
        /// Outside the EU.
        flash: Uuid,
        /// Paid in dollars.
        dollars: Uuid,
        decision: Uuid,
    }

    impl Desk {
        /// Clara writes ads, which hold no personal data, and answers customers, which does.
        async fn new() -> Self {
            let app = Running::new().await;
            let cookie = app.sign_in().await;
            let now = app.clock.now();
            let mut work = app
                .database
                .store()
                .begin(WorkspaceId::FIRST)
                .await
                .unwrap();
            let file = include_str!("../../../seed/example.json");
            assert!(example::add(&mut work, file, now).await.unwrap());
            let mut ids = Vec::new();
            for (provider, eu, name, kind, cents, currency) in [
                ("Mistral", true, "Large", "language", 200_i64, "EUR"),
                ("Mistral", true, "Small", "language", 20, "EUR"),
                ("DeepSeek", false, "Flash", "language", 40, "EUR"),
                ("Mistral", true, "Dollars", "language", 40, "USD"),
                ("TypeSafe", true, "Jev", "decision", 1, "EUR"),
            ] {
                sqlx::query(
                    "insert into app.providers (id, name, hosted_in_eu) values ($1, $2, $3)
                     on conflict do nothing",
                )
                .bind(Uuid::now_v7())
                .bind(provider)
                .bind(eu)
                .execute(work.connection())
                .await
                .unwrap();
                let id = Uuid::now_v7();
                sqlx::query(
                    "insert into app.models (id, provider_id, name, kind, hosted_in_eu,
                                             allowed_for_personal_data, input_cents, output_cents, currency)
                     select $1, id, $3, $4, $5, $5, $6, 3 * $6, $7 from app.providers where name = $2",
                )
                .bind(id)
                .bind(provider)
                .bind(name)
                .bind(kind)
                .bind(eu)
                .bind(cents)
                .bind(currency)
                .execute(work.connection())
                .await
                .unwrap();
                ids.push(id);
            }
            let clara: Uuid = sqlx::query_scalar("select id from app.agents where name = 'Clara'")
                .fetch_one(work.connection())
                .await
                .unwrap();
            for (kind, personal) in [(KIND, false), ("answers to customers", true)] {
                sqlx::query(
                    "insert into app.agent_models (id, agent_id, task_kind, model_id, backup_model_id,
                                                   personal_data, chosen_at)
                     values ($1, $2, $3, $4, $5, $6, $7)",
                )
                .bind(Uuid::now_v7())
                .bind(clara)
                .bind(kind)
                .bind(ids[0])
                .bind(ids[1])
                .bind(personal)
                .bind(now)
                .execute(work.connection())
                .await
                .unwrap();
            }
            work.commit().await.unwrap();
            Self {
                app,
                cookie,
                clara,
                large: ids[0],
                small: ids[1],
                flash: ids[2],
                dollars: ids[3],
                decision: ids[4],
            }
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn ask(&self, method: &str, path: &str, body: &Value) -> Answer {
            let path = format!("/api/v1{path}");
            let body = if body.is_null() {
                String::new()
            } else {
                body.to_string()
            };
            self.app.ask(method, &path, &self.cookie, &body).await
        }

        async fn all(&self) -> Value {
            let answer = self.ask("GET", "/models", &Value::Null).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        fn path(&self) -> String {
            format!("/agents/{}/models", self.clara)
        }

        /// The ads of Clara, as her page shows them.
        async fn ads(&self) -> Value {
            let answer = self.ask("GET", &self.path(), &Value::Null).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            of_kind(&answer.body, KIND)
        }

        async fn change(&self, model: Uuid, backup: Uuid) -> Answer {
            let choice = self.ads().await["choice"].clone();
            let body = json!({ "choice": choice, "model": model, "backup": backup });
            self.ask("PUT", &self.path(), &body).await
        }

        async fn undo(&self, choice: &Value) -> Answer {
            let path = format!("{}/undo", self.path());
            self.ask("POST", &path, &json!({ "choice": choice })).await
        }

        /// A call for a task of Clara. `instead_of` is the model that was silent.
        async fn called(
            &self,
            model: Uuid,
            state: &str,
            at: OffsetDateTime,
            instead_of: Option<Uuid>,
        ) {
            let mut work = self.begin().await;
            let maya = "select id from app.agents where name = 'Maya'";
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "insert into app.tasks (id, agent_id, checker_id, kind, title, why, started_at)
                 select $1, $2, ({maya}), $3, 'Test a new headline', 'It is in the plan.', $4
                  where not exists (select from app.tasks)"
            )))
            .bind(Uuid::now_v7())
            .bind(self.clara)
            .bind(KIND)
            .bind(at)
            .execute(work.connection())
            .await
            .unwrap();
            sqlx::query(
                "insert into app.model_calls (id, agent_id, task_id, model_id, instead_of_model_id,
                         personal_data, region, at, state, input_tokens, output_tokens, cost_millionths,
                         currency, ms)
                 select $1, $2, t.id, $3, $4, false, 'eu', $5, $6,
                        case when $6 = 'answered' then 1000 end, case when $6 = 'answered' then 100 end,
                        case when $6 = 'answered' then 260000 else 0 end, 'EUR', 5
                   from app.tasks t",
            )
            .bind(Uuid::now_v7())
            .bind(self.clara)
            .bind(model)
            .bind(instead_of)
            .bind(at)
            .bind(state)
            .execute(work.connection())
            .await
            .unwrap();
            work.commit().await.unwrap();
        }
    }

    fn of_kind(page: &Value, kind: &str) -> Value {
        let work = page["work"].as_array().unwrap();
        work.iter().find(|one| one["kind"] == kind).unwrap().clone()
    }

    fn named(page: &Value, list: &str, name: &str) -> Value {
        let all = page[list].as_array().unwrap();
        all.iter().find(|one| one["name"] == name).unwrap().clone()
    }

    fn eur(millionths: i64) -> Value {
        json!([{ "millionths": millionths, "currency": "EUR" }])
    }

    #[tokio::test]
    async fn without_a_provider_there_is_nothing_to_show() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        let answer = app.ask("GET", "/api/v1/models", &cookie, "").await;
        assert_eq!(answer.status, 200);
        let nothing = json!({ "cost": [], "models": [], "providers": [], "work": [] });
        assert_eq!(answer.body, nothing);
        assert_eq!(app.ask("GET", "/api/v1/models", "", "").await.status, 401);
    }

    #[tokio::test]
    async fn every_model_says_who_runs_it_what_it_does_and_what_it_costs() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        desk.called(desk.large, "answered", now, None).await;
        desk.called(desk.small, "answered", now, None).await;
        let page = desk.all().await;
        assert_eq!(page["cost"], eur(520_000));
        assert_eq!(
            named(&page, "models", "Large"),
            json!({
                "id": desk.large,
                "name": "Large",
                "provider": "Mistral",
                "hostedInEu": true,
                "writes": true,
                "usedFor": ["ad copy", "answers to customers"],
                "isBackup": false,
                "agents": 1,
                "cost": eur(260_000),
                "quietSince": null,
            })
        );
        let small = named(&page, "models", "Small");
        assert_eq!(
            (&small["isBackup"], &small["agents"]),
            (&json!(true), &json!(0))
        );
        assert_eq!(small["usedFor"], json!([]));
        assert_eq!(named(&page, "models", "Jev")["writes"], false);
        assert_eq!(
            named(&page, "providers", "Mistral"),
            json!({ "name": "Mistral", "inUse": 2, "cost": eur(520_000), "quietSince": null, "onBackup": 0 })
        );
        assert_eq!(named(&page, "providers", "DeepSeek")["inUse"], 0);
        let ads = of_kind(&page, KIND);
        assert_eq!(ads["name"], "Clara");
        assert_eq!(ads["business"]["name"], "Invoice check");
        assert_eq!(
            (&ads["model"], &ads["backup"]),
            (&json!("Large"), &json!("Small"))
        );
        assert_eq!(ads["cost"], eur(520_000));
        assert_eq!(of_kind(&page, "answers to customers")["cost"], json!([]));
    }

    #[tokio::test]
    async fn a_provider_that_does_not_answer_says_since_when_and_who_is_on_a_backup() {
        let desk = Desk::new().await;
        // From now on the ads are written with a model of the other provider.
        assert_eq!(desk.change(desk.flash, desk.large).await.status, 200);
        let since = desk.app.clock.now();
        desk.called(desk.flash, "silent", since, None).await;
        let later = since + Duration::seconds(1);
        desk.called(desk.large, "answered", later, Some(desk.flash))
            .await;
        let page = desk.all().await;
        let when = since
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        assert_eq!(named(&page, "models", "Flash")["quietSince"], when);
        assert_eq!(named(&page, "models", "Large")["quietSince"], Value::Null);
        let away = named(&page, "providers", "DeepSeek");
        assert_eq!(
            (&away["quietSince"], &away["onBackup"]),
            (&json!(when), &json!(1))
        );
        // Another model does the work now, and the silent one is only its backup.
        assert_eq!(desk.change(desk.large, desk.flash).await.status, 200);
        let page = desk.all().await;
        let away = named(&page, "providers", "DeepSeek");
        assert_eq!(
            (&away["quietSince"], &away["onBackup"]),
            (&json!(when), &json!(0))
        );
        // Now nobody needs that provider.
        assert_eq!(desk.change(desk.large, desk.small).await.status, 200);
        let page = desk.all().await;
        let away = named(&page, "providers", "DeepSeek");
        assert_eq!(
            (&away["quietSince"], &away["onBackup"]),
            (&Value::Null, &json!(0))
        );
    }

    #[tokio::test]
    async fn a_provider_that_answers_with_one_model_is_not_away() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        desk.called(desk.large, "silent", now, None).await;
        desk.called(
            desk.small,
            "answered",
            now + Duration::seconds(1),
            Some(desk.large),
        )
        .await;
        let page = desk.all().await;
        assert!(named(&page, "models", "Large")["quietSince"].is_string());
        let mistral = named(&page, "providers", "Mistral");
        assert_eq!(mistral["quietSince"], Value::Null);
    }

    #[tokio::test]
    async fn what_a_model_cost_stays_with_it_after_a_change() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        desk.called(desk.large, "answered", now, None).await;
        desk.change(desk.flash, desk.large).await;
        let ads = desk.ads().await;
        assert_eq!(ads["cost"], eur(260_000));
        assert_eq!(named(&ads, "options", "Large")["cost"], eur(260_000));
        assert_eq!(named(&ads, "options", "Flash")["cost"], json!([]));
    }

    #[tokio::test]
    async fn r20_what_a_model_may_not_do_is_listed_with_the_reason_and_refused() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        desk.called(desk.large, "answered", now, None).await;
        let page = desk.ask("GET", &desk.path(), &Value::Null).await.body;
        let ads = of_kind(&page, KIND);
        let customers = of_kind(&page, "answers to customers");
        let refused = |work: &Value, id: Uuid| {
            let options = work["options"].as_array().unwrap();
            let option = options.iter().find(|one| one["id"] == json!(id));
            option.map(|one| one["refused"].clone())
        };
        assert_eq!(customers["personalData"], true);
        assert_eq!(
            refused(&customers, desk.flash),
            Some(json!("personal-data"))
        );
        assert_eq!(refused(&customers, desk.small), Some(Value::Null));
        assert_eq!(refused(&ads, desk.flash), Some(Value::Null));
        assert_eq!(refused(&ads, desk.dollars), Some(json!("currency")));
        // It does not write, so it can do no such work.
        assert_eq!(refused(&ads, desk.decision), None);
        // The same words with it: 1,000 tokens in at 40 cents a million, and 100 out at 120.
        let flash = ads["options"].as_array().unwrap().iter();
        let flash = flash.clone().find(|one| one["name"] == "Flash").unwrap();
        assert_eq!(
            flash["wouldCost"],
            json!({ "millionths": 52_000, "currency": "EUR" })
        );
        assert_eq!(customers["options"][0]["wouldCost"], Value::Null);

        for pair in [(desk.flash, desk.large), (desk.large, desk.flash)] {
            let body = json!({ "choice": customers["choice"], "model": pair.0, "backup": pair.1 });
            let answer = desk.ask("PUT", &desk.path(), &body).await;
            assert_eq!(answer.status, 409);
            assert_eq!(answer.body["type"], "model-refused");
        }
        let still = desk.ask("GET", &desk.path(), &Value::Null).await.body;
        assert_eq!(
            of_kind(&still, "answers to customers")["choice"],
            customers["choice"]
        );
    }

    #[tokio::test]
    async fn the_owner_chooses_another_model_and_takes_it_back() {
        let desk = Desk::new().await;
        let before = desk.ads().await;
        assert_eq!(before["undoUntil"], Value::Null);
        let answer = desk.change(desk.flash, desk.large).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let ads = of_kind(&answer.body, KIND);
        assert_eq!(
            (&ads["model"], &ads["backup"]),
            (&json!(desk.flash), &json!(desk.large))
        );
        let until = desk.app.clock.now() + Duration::minutes(10);
        let until = until
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        assert_eq!(ads["undoUntil"], until);
        assert_eq!(of_kind(&desk.all().await, KIND)["model"], "Flash");

        // A window that still shows the old choice changes nothing, and takes nothing back.
        let body = json!({ "choice": before["choice"], "model": desk.small, "backup": desk.large });
        let late = desk.ask("PUT", &desk.path(), &body).await;
        assert_eq!(
            (late.status, &late.body["type"]),
            (409, &json!("models-changed"))
        );
        assert_eq!(desk.undo(&before["choice"]).await.status, 409);

        let back = desk.undo(&ads["choice"]).await;
        assert_eq!(back.status, 200, "{}", back.body);
        let back = of_kind(&back.body, KIND);
        assert_eq!(
            (&back["model"], &back["backup"]),
            (&json!(desk.large), &json!(desk.small))
        );
        assert_eq!(back["undoUntil"], Value::Null);

        let mut work = desk.begin().await;
        let logged: Vec<String> = sqlx::query_scalar(
            "select actor from app.audit_log where event = 'models_changed' order by id",
        )
        .fetch_all(work.connection())
        .await
        .unwrap();
        assert_eq!(logged, ["owner", "owner"]);
    }

    #[tokio::test]
    async fn after_ten_minutes_a_choice_stays() {
        let desk = Desk::new().await;
        let answer = desk.change(desk.flash, desk.large).await;
        let ads = of_kind(&answer.body, KIND);
        desk.app.clock.pass(Duration::minutes(10));
        assert_eq!(desk.ads().await["undoUntil"], Value::Null);
        let late = desk.undo(&ads["choice"]).await;
        assert_eq!(
            (late.status, &late.body["type"]),
            (409, &json!("undo-over"))
        );
        assert_eq!(late.body["action"], "Choose the model again.");
    }

    #[tokio::test]
    async fn what_makes_no_sense_changes_nothing() {
        let desk = Desk::new().await;
        let before = desk.ads().await;
        for (model, backup) in [
            (desk.large, desk.large),
            (Uuid::now_v7(), desk.large),
            (desk.decision, desk.large),
        ] {
            assert_eq!(desk.change(model, backup).await.status, 400);
        }
        assert_eq!(desk.change(desk.dollars, desk.large).await.status, 409);
        // The same again is no change, so there is nothing to undo.
        let same = desk.change(desk.large, desk.small).await;
        assert_eq!(of_kind(&same.body, KIND), before);
        // The choice of one agent is not that of another one.
        let mut work = desk.begin().await;
        let maya: Uuid = sqlx::query_scalar("select id from app.agents where name = 'Maya'")
            .fetch_one(work.connection())
            .await
            .unwrap();
        drop(work);
        let body = json!({ "choice": before["choice"], "model": desk.small, "backup": desk.large });
        let path = format!("/agents/{maya}/models");
        assert_eq!(desk.ask("PUT", &path, &body).await.status, 409);
        let nobody = format!("/agents/{}/models", Uuid::now_v7());
        assert_eq!(desk.ask("PUT", &nobody, &body).await.status, 404);
        assert_eq!(desk.ask("GET", &nobody, &Value::Null).await.status, 404);
        assert_eq!(desk.ads().await, before);
    }

    /// Each page needs one connection to the database at a time. With two, many at once would wait for each
    /// other until all of them give up.
    #[tokio::test]
    async fn many_pages_at_once_all_get_an_answer() {
        let desk = Desk::new().await;
        let path = format!("/api/v1{}", desk.path());
        let mut asked = tokio::task::JoinSet::new();
        for _ in 0..40 {
            let (address, path, cookie) = (desk.app.address, path.clone(), desk.cookie.clone());
            asked.spawn(async move { ask(address, "GET", &path, &cookie, "").await.status });
        }
        let all = tokio::time::timeout(std::time::Duration::from_secs(10), asked.join_all()).await;
        let all = all.expect("they do not wait for each other");
        assert!(all.iter().all(|status| *status == 200), "{all:?}");
    }
}
