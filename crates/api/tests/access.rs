//! What the AI costs, over HTTP.
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

/// In a module, so that `just test-one access_costs` finds them.
mod access_costs {
    use growthos_domain::{Clock, Currency, Money, ProviderId, WorkspaceId};
    use growthos_gate::{
        self as gate, Deadline, Decided, NewQuestion, NoAnswer, Outcome, Proposer,
        RaiseProviderLimit,
    };
    use growthos_runtime::{example, records};
    use growthos_store::Work;
    use serde_json::{Value, json};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    use super::common::{Answer, Running};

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

        async fn id_of(&self, provider: &str) -> String {
            let id = &self::provider(&self.page().await, provider)["id"];
            id.as_str().unwrap().to_owned()
        }

        async fn set_limit(&self, id: &str, cookie: &str, body: &Value) -> Answer {
            let path = format!("/api/v1/access/providers/{id}/limit");
            self.app.ask("PUT", &path, cookie, &body.to_string()).await
        }

        /// `limit` in cents.
        async fn limited(&self, provider: &str, limit: i64) -> Value {
            let id = self.id_of(provider).await;
            let body = json!({ "limitCents": limit });
            let answer = self.set_limit(&id, &self.cookie, &body).await;
            assert_eq!(answer.status, 200, "{}", answer.body);
            self::provider(&answer.body, provider)
        }

        /// What an agent does kind by kind, and with which backup.
        async fn choose(&self, agent: &str, kind: &str, model: &str, backup: &str) {
            self.run(&format!(
                "insert into app.agent_models (id, agent_id, task_kind, model_id, backup_model_id, personal_data, chosen_at)
                 select gen_random_uuid(), a.id, '{kind}', m.id, b.id, false, now()
                   from app.agents a, app.models m, app.models b
                  where a.name = '{agent}' and m.name = '{model}' and b.name = '{backup}'"
            ))
            .await;
        }

        /// Clara asks for a higher limit of Mistral this month, as the router does when her step does not fit.
        async fn asks_for_more(&self, from: i64) -> String {
            let mistral: Uuid = self.id_of("Mistral").await.parse().unwrap();
            let mut work = self.begin().await;
            let agents = records::agents(&mut work).await.unwrap();
            let who = agents.into_iter().find(|one| one.name == "Clara").unwrap();
            let from_agent = Proposer {
                agent: who.id,
                team: who.team,
                role: who.role,
                business: who.business,
                permission: who.permission,
            };
            let limit = Money {
                cents: from,
                currency: Currency::EUR,
            };
            let raise = RaiseProviderLimit::new(ProviderId::from(mistral), limit, from * 2);
            let key = format!("provider_limit:{mistral}:2026-12:{from}:first");
            let now = self.app.clock.now();
            let asked = gate::propose(&mut work, &from_agent, &raise, &key, Some(&QUESTION), now);
            let Outcome::Asked(_, question) = asked.await.unwrap() else {
                panic!("the owner is asked")
            };
            work.commit().await.unwrap();
            Uuid::from(question).to_string()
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

    const DECIDED: Decided<'static> = Decided {
        short: "Decided",
        text: "It is decided.",
    };
    const QUESTION: NewQuestion<'static> = NewQuestion {
        question: "Raise the monthly limit of Mistral?",
        recommendation: "Raise it.",
        why: "The next step could pass the limit.",
        cost: "Up to €10 more a month.",
        yes: "Raise the limit",
        no: "Keep €10",
        after_yes: DECIDED,
        after_no: DECIDED,
        last_time: None,
        no_answer: NoAnswer {
            text: "the limit stays.",
            then: None,
        },
        deadline: Deadline::None,
        starts_at: None,
        filter: None,
        plan: &[],
        proof: &[],
        always: None,
    };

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
            json!({
                "providers": [], "spent": [], "perTask": null, "perTaskBefore": null,
                "canConnect": [{ "name": "Mistral", "hosted": "eu-and-efta", "currency": "EUR" }],
            })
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
        let ids = [desk.id_of("Mistral").await, desk.id_of("DeepSeek").await];
        let when = last
            .replace_nanosecond(0)
            .unwrap()
            .format(&time::format_description::well_known::Rfc3339)
            .unwrap();
        assert_eq!(
            provider(&page, "Mistral"),
            json!({
                "id": ids[0], "name": "Mistral", "connected": false, "keySavedAt": null, "hosted": "eu-and-efta", "inUse": 2, "cost": eur(123), "lastUsedAt": when,
                "agents": 1, "currency": "EUR", "limit": null,
            })
        );
        assert_eq!(
            provider(&page, "DeepSeek"),
            json!({
                "id": ids[1], "name": "DeepSeek", "connected": false, "keySavedAt": null, "hosted": "outside-eu", "inUse": 0, "cost": [], "lastUsedAt": null,
                "agents": 0, "currency": "EUR", "limit": null,
            })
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

    /// Millionths of a cent in one cent.
    const CENT: i64 = 1_000_000;

    /// F74: the owner sets it, and that is the yes itself. The log says who, for whom, and from what to what.
    #[tokio::test]
    async fn r26_provider_limit_is_set_by_the_owner_and_written_into_the_log() {
        let desk = Desk::new().await;
        let first = desk.limited("Mistral", 80_000).await;
        assert_eq!(
            first["limit"],
            json!({
                "cents": 80_000, "millionths": 0, "stands": "below", "question": null,
                "withBackup": 0, "withoutBackup": 0,
            })
        );
        assert_eq!(
            desk.limited("Mistral", 100).await["limit"]["cents"],
            json!(100)
        );
        assert_eq!(
            provider(&desk.page().await, "DeepSeek")["limit"],
            Value::Null
        );
        let mut work = desk.begin().await;
        let log: Vec<(String, bool, Value)> = sqlx::query_as(
            "select actor::text, actor_id = (select id from app.members), detail from app.audit_log
              where event = 'provider_limit_changed' order by at, id",
        )
        .fetch_all(work.connection())
        .await
        .unwrap();
        let id = desk.id_of("Mistral").await;
        let euros = |cents: i64| json!({ "cents": cents, "currency": "EUR" });
        assert_eq!(
            log,
            [
                (
                    "owner".to_owned(),
                    true,
                    json!({ "provider": id, "from": null, "to": euros(80_000) })
                ),
                (
                    "owner".to_owned(),
                    true,
                    json!({ "provider": id, "from": euros(80_000), "to": euros(100) })
                ),
            ]
        );
    }

    #[tokio::test]
    async fn r26_provider_limit_of_nobody_or_of_nonsense_is_refused() {
        let desk = Desk::new().await;
        let id = desk.id_of("Mistral").await;
        let good = json!({ "limitCents": 100 });
        assert_eq!(desk.set_limit(&id, "", &good).await.status, 401);
        let nobody = Uuid::now_v7().to_string();
        let unknown = desk.set_limit(&nobody, &desk.cookie, &good).await;
        assert_eq!(unknown.status, 404);
        for bad in [
            json!({ "limitCents": -100 }),
            json!({ "limitCents": 0 }),
            json!({ "limitCents": 150 }),
            json!({ "limitCents": 1_000_000_001 }),
            json!({ "limitCents": 1.5 }),
            json!({ "limitCents": null }),
            json!({}),
        ] {
            let answer = desk.set_limit(&id, &desk.cookie, &bad).await;
            assert_eq!(answer.status, 400, "{bad}");
        }
        assert_eq!(
            provider(&desk.page().await, "Mistral")["limit"],
            Value::Null
        );
        desk.limited("Mistral", 1_000_000_000).await;
    }

    /// R-26: from 80% on the page says so. All agents count, and only this month.
    #[tokio::test]
    async fn r26_provider_limit_says_when_it_is_near() {
        let desk = Desk::new().await;
        let now = desk.app.clock.now();
        let (clara, chief) = (desk.task("Clara").await, desk.task("Victoria").await);
        desk.call(
            clara,
            "Large",
            now - Duration::days(40),
            ("answered", 900 * CENT),
        )
        .await;
        desk.call(clara, "Flash", now, ("answered", 900 * CENT))
            .await;
        desk.call(clara, "Large", now, ("answered", 400 * CENT))
            .await;
        desk.call(chief, "Small", now, ("answered", 400 * CENT - 1))
            .await;
        let stands = |one: &Value| {
            let limit = &one["limit"];
            (
                limit["millionths"].as_i64().unwrap(),
                limit["stands"].clone(),
            )
        };
        let below = desk.limited("Mistral", 1000).await;
        assert_eq!(stands(&below), (800 * CENT - 1, json!("below")));
        desk.call(chief, "Small", now, ("answered", 1)).await;
        let near = provider(&desk.page().await, "Mistral");
        assert_eq!(stands(&near), (800 * CENT, json!("near")));
        // What was spent is all of it, and nothing more has been asked for.
        assert_eq!(stands(&desk.limited("Mistral", 800).await).1, json!("near"));
        // The owner set it below what was already spent.
        assert_eq!(
            stands(&desk.limited("Mistral", 700).await).1,
            json!("reached")
        );
        assert_eq!(near["limit"]["question"], Value::Null);
    }

    #[tokio::test]
    async fn r26_provider_limit_that_an_agent_asked_about_leads_to_the_question() {
        let desk = Desk::new().await;
        desk.limited("Mistral", 1000).await;
        // Next month and another limit are other questions.
        let question = desk.asks_for_more(1000).await;
        let asked = provider(&desk.page().await, "Mistral")["limit"].clone();
        assert_eq!(
            (&asked["stands"], &asked["question"]),
            (&json!("reached"), &json!(question))
        );
        let other = desk.limited("Mistral", 1200).await;
        assert_eq!(other["limit"]["stands"], "below");
        desk.limited("Mistral", 1000).await;

        let path = format!("/api/v1/questions/{question}/answer");
        let no = json!({ "choice": "no" }).to_string();
        let answer = desk.app.ask("POST", &path, &desk.cookie, &no).await;
        assert!(answer.status < 300, "{}", answer.body);
        // Nothing waits for the owner any more, and the limit holds.
        let kept = provider(&desk.page().await, "Mistral")["limit"].clone();
        assert_eq!(
            (&kept["stands"], &kept["question"]),
            (&json!("reached"), &Value::Null)
        );
    }

    #[tokio::test]
    async fn r26_provider_limit_that_the_owner_sets_lets_waiting_work_go_on() {
        let desk = Desk::new().await;
        desk.limited("Mistral", 1000).await;
        let question = desk.asks_for_more(1000).await;
        let task = desk.task("Clara").await;
        desk.run(&format!(
            "update app.tasks set state = 'waiting', limit_waits_until = '2027-01-01Z', limit_action_id =
                    (select action_id from app.questions where id = '{question}') where id = '{task}'"
        ))
        .await;
        desk.limited("Mistral", 2000).await;
        let mut work = desk.begin().await;
        let waits: bool =
            sqlx::query_scalar("select limit_action_id is not null from app.tasks where id = $1")
                .bind(task)
                .fetch_one(work.connection())
                .await
                .unwrap();
        assert!(!waits);
    }

    /// It was known without a key, and it gets a new limit with one.
    #[tokio::test]
    async fn r26_provider_limit_of_one_that_is_connected_lets_waiting_work_go_on() {
        let desk = Desk::new().await;
        desk.limited("Mistral", 1000).await;
        let question = desk.asks_for_more(1000).await;
        let task = desk.task("Clara").await;
        desk.run(&format!(
            "update app.tasks set state = 'waiting', limit_waits_until = '2027-01-01Z', limit_action_id =
                    (select action_id from app.questions where id = '{question}') where id = '{task}'"
        ))
        .await;
        let new = json!({ "name": "Mistral", "key": "an invented key", "limitCents": 200_000 });
        let path = "/api/v1/access/providers";
        let answer = desk
            .app
            .ask("POST", path, &desk.cookie, &new.to_string())
            .await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let mut work = desk.begin().await;
        let waits: bool =
            sqlx::query_scalar("select limit_action_id is not null from app.tasks where id = $1")
                .bind(task)
                .fetch_one(work.connection())
                .await
                .unwrap();
        assert!(!waits);
    }

    #[tokio::test]
    async fn r26_provider_limit_counts_who_has_a_backup_elsewhere() {
        let desk = Desk::new().await;
        desk.choose("Clara", "ad copy", "Large", "Flash").await;
        desk.choose("Clara", "email", "Small", "Flash").await;
        desk.choose("Victoria", "plans", "Large", "Small").await;
        // Its backup is of Mistral, so it does no work there.
        desk.choose("Otto", "checks", "Flash", "Large").await;
        let task = desk.task("Otto").await;
        let now = desk.app.clock.now();
        desk.call(task, "Large", now, ("answered", 101 * CENT))
            .await;
        let mistral = desk.limited("Mistral", 100).await;
        assert_eq!(mistral["agents"], 3);
        let counts = |one: &Value| {
            let limit = &one["limit"];
            (limit["withBackup"].clone(), limit["withoutBackup"].clone())
        };
        assert_eq!(counts(&mistral), (json!(1), json!(1)));
        // Nobody can go to a provider that is at its limit as well.
        desk.call(task, "Flash", now, ("answered", 101 * CENT))
            .await;
        desk.limited("DeepSeek", 100).await;
        let mistral = provider(&desk.page().await, "Mistral");
        assert_eq!(counts(&mistral), (json!(0), json!(2)));
    }

    /// The limit is in the currency of the models that agents can choose.
    #[tokio::test]
    async fn r26_provider_limit_is_in_the_currency_of_its_models() {
        let desk = Desk::new().await;
        desk.run("update app.models set currency = 'USD' where name = 'Flash'")
            .await;
        let task = desk.task("Clara").await;
        let now = desk.app.clock.now();
        desk.call(task, "Flash", now, ("answered", 5)).await;
        let flash = desk.limited("DeepSeek", 1000).await;
        assert_eq!(
            (&flash["currency"], &flash["limit"]["millionths"]),
            (&json!("USD"), &json!(5))
        );
        let mut work = desk.begin().await;
        let kept: String = sqlx::query_scalar(
            "select limit_currency::text from app.providers where name = 'DeepSeek'",
        )
        .fetch_one(work.connection())
        .await
        .unwrap();
        assert_eq!(kept, "USD");
    }
}
