//! What the AI costs, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one access_costs` finds them.
mod access_costs {
    use growthos_domain::{Clock, WorkspaceId};
    use growthos_runtime::example;
    use growthos_store::Work;
    use serde_json::{Value, json};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    use super::common::Running;

    struct Desk {
        app: Running,
        cookie: String,
    }

    impl Desk {
        /// The example company, with its models and without a limit or a call.
        async fn new() -> Self {
            Self::later(Duration::ZERO).await
        }

        async fn later(time: Duration) -> Self {
            let app = Running::new().await;
            app.clock.pass(time);
            let cookie = app.sign_in().await;
            let desk = Self { app, cookie };
            let mut work = desk.begin().await;
            let file = include_str!("../../../seed/example.json");
            let now = desk.app.clock.now();
            assert!(example::add(&mut work, file, now).await.unwrap());
            work.commit().await.unwrap();
            for (provider, name, eu, kind, currency) in [
                ("Mistral", "Large", true, "language", "EUR"),
                ("Mistral", "Small", true, "language", "EUR"),
                ("DeepSeek", "Flash", false, "language", "EUR"),
                ("TypeSafe", "Jev", true, "decision", "EUR"),
                ("TypeSafe", "Jev US", false, "decision", "USD"),
            ] {
                desk.run(&format!(
                    "insert into app.providers (id, name, hosted_in_eu)
                     values (gen_random_uuid(), '{provider}', {eu}) on conflict do nothing"
                ))
                .await;
                desk.run(&format!(
                    "insert into app.models (id, provider_id, name, kind, hosted_in_eu,
                            allowed_for_personal_data, input_cents, output_cents, currency)
                     select gen_random_uuid(), id, '{name}', '{kind}', {eu}, {eu}, 100, 300, '{currency}'
                       from app.providers where name = '{provider}'"
                ))
                .await;
            }
            desk
        }

        async fn begin(&self) -> Work {
            let store = self.app.database.store();
            store.begin(WorkspaceId::FIRST).await.unwrap()
        }

        async fn run(&self, change: &str) {
            let mut work = self.begin().await;
            sqlx::query(sqlx::AssertSqlSafe(change.to_owned()))
                .execute(work.connection())
                .await
                .unwrap();
            work.commit().await.unwrap();
        }

        async fn page(&self) -> Value {
            let path = "/api/v1/access";
            let answer = self.app.ask("GET", path, &self.cookie, "").await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            answer.body
        }

        /// The name of somebody in a shared team.
        async fn shared(&self) -> String {
            let chart = self
                .app
                .ask("GET", "/api/v1/agents/chart", &self.cookie, "")
                .await
                .body;
            let name = &chart["shared"][0]["agents"][0]["name"];
            name.as_str().unwrap().to_owned()
        }

        async fn task(&self, agent: &str) -> Uuid {
            let id = Uuid::now_v7();
            self.run(&format!(
                "insert into app.tasks (id, agent_id, checker_id, kind, title, why, started_at)
                 select '{id}', a.id, c.id, 'ad copy', 'Test a headline', 'It is in the plan.', '2026-01-01Z'
                   from app.agents a, app.agents c
                  where a.name = '{agent}' and c.name = (select min(name) from app.agents where name <> '{agent}')"
            ))
            .await;
            id
        }

        /// Whether it is done or failed, with proof, checked by who it should be.
        async fn over(&self, task: Uuid, state: &str, at: OffsetDateTime) {
            self.run(&format!(
                "insert into app.task_proof (id, task_id, round, kind, label, url)
                 values (gen_random_uuid(), '{task}', 1, 'link', 'The headline', 'https://example.com/')"
            ))
            .await;
            self.run(&format!(
                "update app.tasks set state = '{state}', finished_at = to_timestamp({}),
                        checked_by = case when '{state}' = 'done' then checker_id end,
                        remark = case when '{state}' = 'failed' then 'It did not work.' end
                  where id = '{task}'",
                at.unix_timestamp()
            ))
            .await;
        }

        async fn call(&self, task: Uuid, model: &str, at: OffsetDateTime, how: (&str, i64)) {
            self.call_by("t.agent_id", task, model, at, how).await;
        }

        /// `who` is a column of the task.
        async fn call_by(
            &self,
            who: &str,
            task: Uuid,
            model: &str,
            at: OffsetDateTime,
            (state, cost): (&str, i64),
        ) {
            self.run(&format!(
                "insert into app.model_calls (id, agent_id, task_id, model_id, personal_data, region, at,
                        state, input_tokens, output_tokens, cost_millionths, currency, ms)
                 select gen_random_uuid(), {who}, t.id, m.id, false, 'eu', to_timestamp({}), '{state}',
                        case when '{state}' = 'answered' then 10 end,
                        case when '{state}' = 'answered' then 10 end, {cost}, m.currency,
                        case when '{state}' <> 'asked' then 5 end
                   from app.tasks t, app.models m where t.id = '{task}' and m.name = '{model}'",
                at.unix_timestamp()
            ))
            .await;
        }
    }

    fn eur(millionths: i64) -> Value {
        json!([{ "millionths": millionths, "currency": "EUR" }])
    }

    fn provider(page: &Value, name: &str) -> Value {
        let all = page["providers"].as_array().unwrap();
        all.iter().find(|one| one["name"] == name).unwrap().clone()
    }

    #[tokio::test]
    async fn without_anything_there_is_nothing_and_a_stranger_sees_not_even_that() {
        let app = Running::new().await;
        let cookie = app.sign_in().await;
        let answer = app.ask("GET", "/api/v1/access", &cookie, "").await;
        assert_eq!(answer.status, 200);
        assert_eq!(
            answer.body,
            json!({ "providers": [], "spent": [], "perTask": null, "perTaskBefore": null })
        );
        assert_eq!(app.ask("GET", "/api/v1/access", "", "").await.status, 401);
    }

    #[tokio::test]
    async fn a_provider_says_where_it_runs_what_it_costs_and_when_it_last_answered() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        let task = desk.task("Clara").await;
        desk.run(
            "insert into app.agent_models (id, agent_id, task_kind, model_id, backup_model_id, personal_data, chosen_at)
             select gen_random_uuid(), a.id, 'ad copy', l.id, s.id, false, now()
               from app.agents a, app.models l, app.models s
              where a.name = 'Clara' and l.name = 'Large' and s.name = 'Small'",
        )
        .await;
        let last = now - Duration::minutes(3);
        desk.call(task, "Large", now - Duration::minutes(9), ("answered", 100))
            .await;
        desk.call(task, "Small", last, ("answered", 20)).await;
        // It cost what it could cost, and nobody was answered.
        desk.call(task, "Small", now - Duration::minutes(1), ("unsure", 3))
            .await;
        let page = desk.page().await;
        let when = last
            .replace_nanosecond(0)
            .unwrap()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        assert_eq!(
            provider(&page, "Mistral"),
            json!({ "name": "Mistral", "hosted": "in-eu", "inUse": 2, "cost": eur(123), "lastUsedAt": when })
        );
        assert_eq!(
            provider(&page, "DeepSeek"),
            json!({ "name": "DeepSeek", "hosted": "outside-eu", "inUse": 0, "cost": [], "lastUsedAt": null })
        );
        assert_eq!(provider(&page, "TypeSafe")["hosted"], "both");
    }

    #[tokio::test]
    async fn the_groups_add_up_to_what_the_ai_cost_beside_what_it_may_cost() {
        let desk = Desk::new().await;
        // One of a business, one of a shared team, the chief, and an auditor of a business.
        desk.run("update app.agents set monthly_limit_cents = 0")
            .await;
        desk.run("update app.agents set monthly_limit_cents = 1000 where name = 'Clara'")
            .await;
        desk.run("update app.agents set monthly_limit_cents = 50 where role = 'Chief'")
            .await;
        desk.run(
            "update app.agents set team_id = (select team_id from app.agents where name = 'Clara')
              where name = 'Otto'",
        )
        .await;
        let now = desk.app.clock.now();
        let (clara, chief) = (desk.task("Clara").await, desk.task("Victoria").await);
        desk.call(clara, "Large", now, ("answered", 700)).await;
        desk.call(chief, "Large", now, ("answered", 30)).await;
        // Still going on, so nobody knows yet.
        desk.call(chief, "Large", now, ("asked", 9_000)).await;
        // The answer to this one never came, so it cost what it could cost.
        let lost = now - Duration::minutes(11);
        desk.call(chief, "Large", lost, ("asked", 4)).await;
        // An auditor counts beside the chief, also in the team of a business.
        let (otto, shared) = (
            desk.task("Otto").await,
            desk.task(&desk.shared().await).await,
        );
        desk.call(otto, "Large", now, ("answered", 200)).await;
        desk.call(shared, "Large", now, ("answered", 6)).await;
        let page = desk.page().await;
        let euros = &page["spent"][0];
        assert_eq!(page["spent"].as_array().unwrap().len(), 1);
        assert_eq!(euros["currency"], "EUR");
        assert_eq!(
            (&euros["millionths"], &euros["limitCents"]),
            (&json!(940), &json!(1050))
        );
        let groups = euros["groups"].as_array().unwrap();
        let of = |name: &str| groups.iter().find(|one| one["group"] == name).unwrap();
        assert_eq!(of("businesses")["millionths"], 700);
        assert_eq!(of("headquarters")["millionths"], 234);
        assert_eq!(of("shared-teams")["millionths"], 6);
        let chart = desk
            .app
            .ask("GET", "/api/v1/agents/chart", &desk.cookie, "")
            .await
            .body;
        let count = |list: &str| -> usize {
            let units = chart[list].as_array().unwrap();
            units
                .iter()
                .map(|one| one["agents"].as_array().unwrap().len())
                .sum()
        };
        let lead = chart["headquarters"].as_array().unwrap().len();
        let auditors = chart["auditors"].as_array().unwrap().len();
        assert!(auditors > 0 && lead > 0 && count("shared") > 0);
        assert_eq!(of("businesses")["agents"], count("businesses"));
        assert_eq!(of("shared-teams")["agents"], count("shared"));
        assert_eq!(of("headquarters")["agents"], lead + auditors);
    }

    #[tokio::test]
    async fn a_dropped_business_keeps_what_it_cost_and_no_longer_counts() {
        let desk = Desk::new().await;
        desk.run("update app.agents set monthly_limit_cents = 0")
            .await;
        desk.run("update app.agents set monthly_limit_cents = 1000 where name = 'Clara'")
            .await;
        let task = desk.task("Clara").await;
        desk.call(task, "Large", desk.app.clock.now(), ("answered", 700))
            .await;
        let before = desk.page().await["spent"][0].clone();
        desk.run("update app.businesses set dropped_at = now() where name = 'Invoice check'")
            .await;
        let after = desk.page().await["spent"][0].clone();
        assert_eq!(after["millionths"], 700);
        assert_eq!(
            (&before["limitCents"], &after["limitCents"]),
            (&json!(1000), &Value::Null)
        );
        let agents = |page: &Value| page["groups"][0]["agents"].as_u64().unwrap();
        assert_eq!(after["groups"][0]["group"], "businesses");
        assert!(agents(&after) < agents(&before));
    }

    #[tokio::test]
    async fn another_currency_stands_by_itself() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        let task = desk.task("Clara").await;
        desk.call(task, "Large", now, ("answered", 700)).await;
        desk.call(task, "Jev US", now, ("answered", 5)).await;
        desk.over(task, "done", now).await;
        let page = desk.page().await;
        let spent: Vec<_> = page["spent"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| (one["currency"].clone(), one["millionths"].clone()))
            .collect();
        assert_eq!(
            spent,
            [(json!("EUR"), json!(700)), (json!("USD"), json!(5))]
        );
        let both = json!([{ "millionths": 700, "currency": "EUR" }, { "millionths": 5, "currency": "USD" }]);
        assert_eq!(page["perTask"], both);
    }

    #[tokio::test]
    async fn a_finished_task_costs_what_all_its_calls_cost_shared_by_the_finished_ones() {
        // Just after midnight in Helsinki, when it is still the month before in UTC.
        let begins = datetime!(2027-02-28 22:00 UTC);
        let now = begins + Duration::minutes(30);
        let desk = Desk::later(now - Running::new().await.clock.now()).await;
        let (first, second) = (desk.task("Clara").await, desk.task("Clara").await);
        // Begun last month, finished in this one.
        desk.call(
            first,
            "Large",
            begins - Duration::days(3),
            ("answered", 100),
        )
        .await;
        desk.call(first, "Large", begins, ("answered", 1)).await;
        desk.call(first, "Large", now, ("asked", 9_000)).await;
        // The answer to this one never came, so it cost what it could cost.
        let lost = now - Duration::minutes(11);
        desk.call(first, "Large", lost, ("asked", 20)).await;
        // Its checker needs a model too.
        desk.call_by("t.checker_id", first, "Large", begins, ("answered", 6))
            .await;
        desk.over(first, "done", begins).await;
        desk.over(second, "done", now).await;
        // Neither of these is finished work.
        let failed = desk.task("Clara").await;
        desk.call(failed, "Large", now, ("answered", 5_000)).await;
        desk.over(failed, "failed", now).await;
        let running = desk.task("Clara").await;
        desk.call(running, "Large", now, ("answered", 5_000)).await;
        let page = desk.page().await;
        // 127 for two tasks, never less than it was.
        assert_eq!(page["perTask"], eur(64));
        assert_eq!(page["perTaskBefore"], Value::Null);

        let before = desk.task("Clara").await;
        desk.call(
            before,
            "Large",
            begins - Duration::days(1),
            ("answered", 40),
        )
        .await;
        desk.over(before, "done", begins - Duration::seconds(1))
            .await;
        let long_ago = desk.task("Clara").await;
        desk.call(
            long_ago,
            "Large",
            begins - Duration::days(40),
            ("answered", 9_000),
        )
        .await;
        desk.over(long_ago, "done", datetime!(2027-01-31 21:59:59 UTC))
            .await;
        let page = desk.page().await;
        assert_eq!(
            (&page["perTask"], &page["perTaskBefore"]),
            (&eur(64), &eur(40))
        );
        // Already February in Helsinki, and still January in UTC.
        let first = desk.task("Clara").await;
        desk.over(first, "done", datetime!(2027-01-31 22:30 UTC))
            .await;
        assert_eq!(desk.page().await["perTaskBefore"], eur(20));
    }

    #[tokio::test]
    async fn a_finished_task_without_a_call_cost_nothing_and_still_counts() {
        let desk = Desk::new().await;
        let task = desk.task("Clara").await;
        desk.over(task, "done", desk.app.clock.now()).await;
        assert_eq!(desk.page().await["perTask"], json!([]));
    }
}
