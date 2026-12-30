//! Industries, businesses, teams and agents against a real Postgres.
#![allow(clippy::unwrap_used)]

/// In a module, so that `just test-one runtime_records` finds them.
mod runtime_records {
    use growthos_domain::gate::Permission;
    use growthos_domain::{AgentId, Currency, IndustryId, Money, TeamId};
    use growthos_runtime::records::{
        self, Agent, Business, Health, NewAgent, NewBusiness, NewTeam, Running, Stage, Team,
        Working,
    };
    use growthos_store::testing::TestDatabase;
    use growthos_store::{Error, Work};
    use time::OffsetDateTime;
    use time::macros::datetime;
    use uuid::Uuid;

    const NOW: OffsetDateTime = datetime!(2026-12-25 08:15 UTC);

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    const fn business(industry: Option<IndustryId>) -> NewBusiness<'static> {
        NewBusiness {
            industry,
            name: "Invoice check",
            stage: Stage::Selling,
            running: Running::Fully,
            health: Some(Health::Good),
        }
    }

    const fn agent(team: TeamId) -> NewAgent<'static> {
        NewAgent {
            team,
            name: "Clara",
            role: "Ads manager",
            permission: Permission::Ask,
            reports_to: None,
            checker: None,
            monthly_limit: eur(5_000),
        }
    }

    async fn shared_team(work: &mut Work) -> TeamId {
        let new = NewTeam {
            business: None,
            name: "Headquarters",
            note: None,
            health: None,
            budget: eur(0),
        };
        records::add_team(work, new).await.unwrap()
    }

    /// Postgres names the constraint that refused, so a test cannot pass for another reason.
    fn refused_by(result: Result<impl std::fmt::Debug, Error>) -> String {
        match result {
            Err(Error::Database(error)) => error
                .into_database_error()
                .and_then(|error| error.constraint().map(str::to_owned))
                .unwrap_or_default(),
            other => format!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn fetch_the_sites_of_a_business_are_names_and_its_own() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let one = records::add_business(&mut work, business(None))
            .await
            .unwrap();
        let other = records::add_business(&mut work, business(None))
            .await
            .unwrap();
        let sites = ["example.com", "www.my-shop.co.uk", "xn--bcher-kva.example"];
        let sites = sites.map(str::to_owned);
        records::set_sites(&mut work, one, &sites).await.unwrap();
        assert_eq!(records::sites(&mut work, one).await.unwrap(), sites);
        assert_eq!(records::sites(&mut work, other).await.unwrap(), [""; 0]);
        work.commit().await.unwrap();

        for name in [
            "",
            "example",
            "Example.com",
            "*.example.com",
            "example.com.",
            ".example.com",
            "example..com",
            "-a.example.com",
            "example.com/prices",
            "https://example.com",
            "example.com:8080",
            "127.0.0.1",
            "[::1]",
            "example.com\n",
            "a b.com",
            // Each part is short enough, and all of it is not.
            &format!("{}com", "a.".repeat(126)),
        ] {
            let mut work = store.begin(workspace).await.unwrap();
            let sites = ["example.com".to_owned(), name.to_owned()];
            let set = records::set_sites(&mut work, one, &sites).await;
            assert_eq!(refused_by(set), "sites_are_names", "{name:?}");
        }

        let mut work = store.begin(workspace).await.unwrap();
        let nothing = sqlx::query("update app.businesses set sites = array[null]")
            .execute(work.connection())
            .await;
        let refused = refused_by(nothing.map_err(Error::from));
        assert_eq!(refused, "sites_are_names");
        drop(work);

        // Nor is it one of another workspace.
        let elsewhere = store.create_workspace("Two").await.unwrap();
        let mut work = store.begin(elsewhere).await.unwrap();
        assert!(records::set_sites(&mut work, one, &[]).await.is_err());
        assert!(records::sites(&mut work, one).await.is_err());
    }

    #[tokio::test]
    async fn an_agent_is_found_with_the_business_of_its_team() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let industry = records::add_industry(&mut work, "Finance tech")
            .await
            .unwrap();
        let invoices = records::add_business(&mut work, business(Some(industry)))
            .await
            .unwrap();
        let new = NewTeam {
            business: Some(invoices),
            name: "Marketing",
            note: None,
            health: None,
            budget: eur(45_000),
        };
        let team = records::add_team(&mut work, new).await.unwrap();
        let clara = records::add_agent(&mut work, agent(team), NOW)
            .await
            .unwrap();
        let shared = shared_team(&mut work).await;
        let new = NewAgent {
            reports_to: Some(clara),
            checker: Some(clara),
            ..agent(shared)
        };
        let other = records::add_agent(&mut work, new, NOW).await.unwrap();
        work.commit().await.unwrap();

        let mut work = store.begin(workspace).await.unwrap();
        let found = Agent {
            id: clara,
            team,
            business: Some(invoices),
            name: "Clara".to_owned(),
            role: "Ads manager".to_owned(),
            face: None,
            permission: Permission::Ask,
            reports_to: None,
            checker: None,
            monthly_limit: eur(5_000),
            since: NOW,
            paused_at: None,
        };
        assert_eq!(
            records::agent(&mut work, clara).await.unwrap(),
            Some(found.clone())
        );
        assert_eq!(
            records::agent(&mut work, other).await.unwrap(),
            Some(Agent {
                id: other,
                team: shared,
                business: None,
                reports_to: Some(clara),
                checker: Some(clara),
                ..found
            })
        );
        assert_eq!(
            records::businesses(&mut work).await.unwrap(),
            [Business {
                id: invoices,
                industry: Some(industry),
                industry_name: Some("Finance tech".to_owned()),
                name: "Invoice check".to_owned(),
                stage: Stage::Selling,
                running: Running::Fully,
                health: Some(Health::Good),
                summary: None,
                paused_at: None,
                dropped: false,
            }]
        );
        let team = |id, business, name: &str| Team {
            id,
            business,
            name: name.to_owned(),
            note: None,
            health: None,
        };
        assert_eq!(
            records::teams(&mut work).await.unwrap(),
            [
                team(
                    found_team(&mut work, clara).await,
                    Some(invoices),
                    "Marketing"
                ),
                team(shared, None, "Headquarters")
            ]
        );
    }

    async fn found_team(work: &mut Work, id: AgentId) -> TeamId {
        records::agent(work, id).await.unwrap().unwrap().team
    }

    /// A word that the table refuses, or that is read back as another one, shows here.
    #[tokio::test]
    async fn every_word_is_read_as_it_was_written() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let team = shared_team(&mut work).await;
        for permission in Permission::ALL {
            let new = NewAgent {
                permission,
                ..agent(team)
            };
            let id = records::add_agent(&mut work, new, NOW).await.unwrap();
            let found = records::agent(&mut work, id).await.unwrap().unwrap();
            assert_eq!(found.permission, permission);
        }
        let mut written = Vec::new();
        for stage in Stage::ALL {
            for running in Running::ALL {
                for health in Health::ALL.map(Some).into_iter().chain([None]) {
                    let new = NewBusiness {
                        stage,
                        running,
                        health,
                        ..business(None)
                    };
                    records::add_business(&mut work, new).await.unwrap();
                    written.push((stage, running, health));
                }
            }
        }
        let found: Vec<_> = records::businesses(&mut work)
            .await
            .unwrap()
            .into_iter()
            .map(|found| (found.stage, found.running, found.health))
            .collect();
        assert_eq!(found, written);
    }

    /// The numbers are in the database, so they never change their meaning.
    #[test]
    fn the_stages_are_numbered_as_in_the_brief() {
        for (stage, number) in [
            (Stage::Brief, 1),
            (Stage::Validating, 2),
            (Stage::Designing, 3),
            (Stage::Building, 4),
            (Stage::Launching, 5),
            (Stage::Selling, 6),
            (Stage::Growing, 7),
        ] {
            assert_eq!(stage as i16, number);
        }
    }

    #[tokio::test]
    async fn d7_nothing_is_found_or_used_from_another_workspace() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let one = store.create_workspace("One").await.unwrap();
        let two = store.create_workspace("Two").await.unwrap();
        let mut work = store.begin(one).await.unwrap();
        let industry = records::add_industry(&mut work, "Finance tech")
            .await
            .unwrap();
        let invoices = records::add_business(&mut work, business(None))
            .await
            .unwrap();
        let team = shared_team(&mut work).await;
        let clara = records::add_agent(&mut work, agent(team), NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();

        let mut work = store.begin(two).await.unwrap();
        assert_eq!(records::agent(&mut work, clara).await.unwrap(), None);
        assert!(records::businesses(&mut work).await.unwrap().is_empty());
        assert!(records::teams(&mut work).await.unwrap().is_empty());
        // A refusal ends the transaction, so each one has its own.
        let refused = records::add_business(&mut work, business(Some(industry))).await;
        assert_eq!(
            refused_by(refused),
            "businesses_workspace_id_industry_id_fkey"
        );
        drop(work);
        let mut work = store.begin(two).await.unwrap();
        let new = NewTeam {
            business: Some(invoices),
            name: "Marketing",
            note: None,
            health: None,
            budget: eur(0),
        };
        let refused = records::add_team(&mut work, new).await;
        assert_eq!(refused_by(refused), "teams_workspace_id_business_id_fkey");
        drop(work);
        let mut work = store.begin(two).await.unwrap();
        let refused = records::add_agent(&mut work, agent(team), NOW).await;
        assert_eq!(refused_by(refused), "agents_workspace_id_team_id_fkey");
        drop(work);
        for (reports_to, checker, key) in [
            (Some(clara), None, "agents_workspace_id_reports_to_fkey"),
            (None, Some(clara), "agents_workspace_id_checker_id_fkey"),
        ] {
            let mut work = store.begin(two).await.unwrap();
            let own = shared_team(&mut work).await;
            let new = NewAgent {
                reports_to,
                checker,
                ..agent(own)
            };
            let refused = records::add_agent(&mut work, new, NOW).await;
            assert_eq!(refused_by(refused), key);
        }
    }

    /// No function reads these yet, so the test asks the table.
    #[tokio::test]
    async fn r25_money_is_stored_as_it_was_given_and_a_new_agent_waits() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let usd = |cents| Money {
            cents,
            currency: Currency::parse("USD").unwrap(),
        };
        let new = NewTeam {
            business: None,
            name: "Marketing",
            note: None,
            health: None,
            budget: usd(45_001),
        };
        let team = records::add_team(&mut work, new).await.unwrap();
        let new = NewAgent {
            monthly_limit: usd(5_002),
            ..agent(team)
        };
        records::add_agent(&mut work, new, NOW).await.unwrap();
        let stored: (i64, i64, String) =
            sqlx::query_as("select budget_cents, spent_cents, currency::text from app.teams")
                .fetch_one(work.connection())
                .await
                .unwrap();
        assert_eq!(stored, (45_001, 0, "USD".to_owned()));
        let stored: (i64, String, String, OffsetDateTime) = sqlx::query_as(
            "select monthly_limit_cents, currency::text, state, since from app.agents",
        )
        .fetch_one(work.connection())
        .await
        .unwrap();
        assert_eq!(stored, (5_002, "USD".to_owned(), "waiting".to_owned(), NOW));
    }

    #[tokio::test]
    async fn the_tables_refuse_what_makes_no_sense() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        records::add_industry(&mut work, "Finance tech")
            .await
            .unwrap();
        records::add_business(&mut work, business(None))
            .await
            .unwrap();
        let team = shared_team(&mut work).await;
        records::add_agent(&mut work, agent(team), NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        for (table, column, value) in [
            ("industries", "name", "''"),
            ("businesses", "name", "''"),
            ("businesses", "stage", "0"),
            ("businesses", "stage", "8"),
            ("businesses", "running", "'x'"),
            ("businesses", "health", "'x'"),
            ("teams", "name", "''"),
            ("teams", "budget_cents", "-1"),
            ("teams", "spent_cents", "-1"),
            ("teams", "currency", "'eur'"),
            ("agents", "name", "''"),
            ("agents", "role", "''"),
            ("agents", "permission", "'x'"),
            ("agents", "monthly_limit_cents", "-1"),
            ("agents", "currency", "'eur'"),
            ("agents", "state", "'x'"),
        ] {
            let mut work = store.begin(workspace).await.unwrap();
            let change = format!("update app.{table} set {column} = {value}");
            let refused = sqlx::query(sqlx::AssertSqlSafe(change))
                .execute(work.connection())
                .await
                .map_err(Error::from);
            assert_eq!(refused_by(refused), format!("{table}_{column}_check"));
        }
    }

    #[tokio::test]
    async fn an_agent_never_checks_itself() {
        let database = TestDatabase::new().await;
        let store = database.store();
        let workspace = store.create_workspace("One").await.unwrap();
        for (column, check) in [
            ("checker_id", "agents_check1"),
            ("reports_to", "agents_check"),
        ] {
            let mut work = store.begin(workspace).await.unwrap();
            let team = shared_team(&mut work).await;
            let clara = records::add_agent(&mut work, agent(team), NOW)
                .await
                .unwrap();
            let change = format!("update app.agents set {column} = id where id = $1");
            let refused = sqlx::query(sqlx::AssertSqlSafe(change))
                .bind(Uuid::from(clara))
                .execute(work.connection())
                .await
                .map_err(Error::from);
            assert_eq!(refused_by(refused), check);
        }
    }

    /// Changes something that no function changes yet.
    async fn set(work: &mut Work, change: &'static str) {
        let changed = sqlx::query(change)
            .execute(work.connection())
            .await
            .unwrap();
        assert_eq!(changed.rows_affected(), 1, "{change}");
    }

    #[tokio::test]
    async fn overview_a_first_day_has_nothing_and_nobody() {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let facts = records::facts(&mut work, Working::Every).await.unwrap();
        assert_eq!((facts.businesses, facts.agents_working), (0, 0));
        assert_eq!(facts.chief, None);
    }

    #[tokio::test]
    async fn overview_leaves_out_a_dropped_business_with_its_agents_and_a_paused_agent() {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let headquarters = shared_team(&mut work).await;
        for name in ["Kept", "Paused", "Dropped"] {
            let new = NewBusiness {
                name,
                ..business(None)
            };
            let id = records::add_business(&mut work, new).await.unwrap();
            let team = NewTeam {
                business: Some(id),
                name: "Marketing",
                budget: eur(0),
                health: None,
                note: None,
            };
            let team = records::add_team(&mut work, team).await.unwrap();
            let new = NewAgent {
                name,
                ..agent(team)
            };
            records::add_agent(&mut work, new, NOW).await.unwrap();
        }
        let new = NewAgent {
            name: "Resting",
            ..agent(headquarters)
        };
        records::add_agent(&mut work, new, NOW).await.unwrap();
        for change in [
            "update app.businesses set paused_at = now() where name = 'Paused'",
            "update app.businesses set dropped_at = now() where name = 'Dropped'",
            "update app.agents set state = 'paused', paused_at = now() where name = 'Resting'",
        ] {
            set(&mut work, change).await;
        }
        let facts = records::facts(&mut work, Working::Every).await.unwrap();
        // A paused business is still one, and its agents stand still (R-09). Those of the dropped one do
        // nothing for it any more.
        assert_eq!((facts.businesses, facts.agents_working), (2, 1));
    }

    #[tokio::test]
    async fn overview_an_agent_works_in_every_state_but_paused() {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let team = shared_team(&mut work).await;
        let new = agent(team);
        records::add_agent(&mut work, new, NOW).await.unwrap();
        for (state, count) in [
            ("working", 1),
            ("talking", 1),
            ("looking", 1),
            ("walking", 1),
            ("waiting", 1),
            ("stuck", 1),
            ("paused", 0),
        ] {
            sqlx::query("update app.agents set state = $1, paused_at = case when $1 = 'paused' then now() end")
                .bind(state)
                .execute(work.connection())
                .await
                .unwrap();
            let facts = records::facts(&mut work, Working::Every).await.unwrap();
            assert_eq!(facts.agents_working, count, "{state}");
        }
    }

    #[tokio::test]
    async fn overview_counts_only_the_agents_of_the_teams_that_work() {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let (one, other) = (shared_team(&mut work).await, shared_team(&mut work).await);
        for team in [one, other, other] {
            records::add_agent(&mut work, agent(team), NOW)
                .await
                .unwrap();
        }
        let every = [one, other];
        for (working, count) in [
            (Working::Every, 3),
            (Working::Only(&every), 3),
            (Working::Only(&every[..1]), 1),
            (Working::Only(&every[1..]), 2),
            (Working::Only(&[]), 0),
        ] {
            let facts = records::facts(&mut work, working).await.unwrap();
            assert_eq!(facts.agents_working, count, "{working:?}");
        }
    }

    #[tokio::test]
    async fn overview_the_chief_is_the_one_of_headquarters() {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let id = records::add_business(&mut work, business(None))
            .await
            .unwrap();
        let team = NewTeam {
            business: Some(id),
            name: "Marketing",
            budget: eur(0),
            health: None,
            note: None,
        };
        let team = records::add_team(&mut work, team).await.unwrap();
        let headquarters = shared_team(&mut work).await;
        for (team, name, role) in [
            (team, "Someone", "Chief"),
            (headquarters, "Clara", "Ads manager"),
            (headquarters, "Victoria", "Chief"),
            (headquarters, "Later", "Chief"),
        ] {
            let new = NewAgent {
                name,
                role,
                ..agent(team)
            };
            records::add_agent(&mut work, new, NOW).await.unwrap();
        }
        let chief = records::facts(&mut work, Working::Every)
            .await
            .unwrap()
            .chief
            .unwrap();
        assert_eq!((&*chief.name, &*chief.role), ("Victoria", "Chief"));
        assert_eq!(chief.face, None);
        set(
            &mut work,
            "update app.agents set face = '/faces/1.webp' where name = 'Victoria'",
        )
        .await;
        let chief = records::facts(&mut work, Working::Every)
            .await
            .unwrap()
            .chief
            .unwrap();
        assert_eq!(chief.face.as_deref(), Some("/faces/1.webp"));
        // One that rests does not plan the day.
        set(
            &mut work,
            "update app.agents set state = 'paused', paused_at = now() where name = 'Victoria'",
        )
        .await;
        let chief = records::facts(&mut work, Working::Every)
            .await
            .unwrap()
            .chief
            .unwrap();
        assert_eq!(chief.name, "Later");
    }

    #[tokio::test]
    async fn overview_knows_nothing_of_another_workspace() {
        let database = TestDatabase::new().await;
        let one = database.store().create_workspace("One").await.unwrap();
        let other = database.store().create_workspace("Other").await.unwrap();
        let mut work = database.store().begin(one).await.unwrap();
        records::add_business(&mut work, business(None))
            .await
            .unwrap();
        let team = shared_team(&mut work).await;
        let new = NewAgent {
            role: "Chief",
            ..agent(team)
        };
        records::add_agent(&mut work, new, NOW).await.unwrap();
        work.commit().await.unwrap();
        let mut work = database.store().begin(other).await.unwrap();
        let facts = records::facts(&mut work, Working::Every).await.unwrap();
        assert_eq!((facts.businesses, facts.agents_working), (0, 0));
        assert_eq!(facts.chief, None);
    }
}
