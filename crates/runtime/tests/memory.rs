//! What agents remember, against a real Postgres.
#![allow(clippy::unwrap_used)]

/// In a module, so that `just test-one memory` finds them.
mod memory {
    use growthos_domain::gate::Permission;
    use growthos_domain::{AgentId, BusinessId, Currency, MemoryId, Money};
    use growthos_runtime::memory::{self, Kind, NewMemory, Restored, Scope, Side, Source};
    use growthos_runtime::records::{self, NewAgent, NewBusiness, NewTeam, Running, Stage};
    use growthos_store::Work;
    use growthos_store::testing::TestDatabase;
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};

    const NOW: OffsetDateTime = datetime!(2026-12-25 08:15 UTC);
    const SAID: OffsetDateTime = datetime!(2026-12-21 07:00 UTC);

    struct Office {
        work: Work,
        business: BusinessId,
        /// Manager of the business.
        maya: AgentId,
        /// Works in the business.
        clara: AgentId,
        /// Manager of another business.
        oliver: AgentId,
        /// Belongs to no business.
        victoria: AgentId,
        _database: TestDatabase,
    }

    async fn hire(
        work: &mut Work,
        business: Option<BusinessId>,
        name: &str,
        role: &str,
    ) -> AgentId {
        let eur = |cents| Money {
            cents,
            currency: Currency::EUR,
        };
        let team = NewTeam {
            business,
            name: "Team",
            note: None,
            health: None,
            budget: eur(0),
        };
        let team = records::add_team(work, team).await.unwrap();
        let new = NewAgent {
            team,
            name,
            role,
            permission: Permission::Ask,
            reports_to: None,
            checker: None,
            monthly_limit: eur(0),
        };
        records::add_agent(work, new, SAID).await.unwrap()
    }

    async fn office() -> Office {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let mut business = Vec::new();
        for name in ["Invoice check", "Late payments"] {
            let new = NewBusiness {
                industry: None,
                name,
                stage: Stage::Selling,
                running: Running::Fully,
                health: None,
            };
            business.push(records::add_business(&mut work, new).await.unwrap());
        }
        Office {
            maya: hire(&mut work, Some(business[0]), "Maya", "Manager").await,
            clara: hire(&mut work, Some(business[0]), "Clara", "Ads manager").await,
            oliver: hire(&mut work, Some(business[1]), "Oliver", "Manager").await,
            victoria: hire(&mut work, None, "Victoria", "Chief").await,
            business: business[0],
            work,
            _database: database,
        }
    }

    fn fact<'a>(text: &'a str, scope: &'a Scope) -> NewMemory<'a> {
        NewMemory {
            kind: Kind::Fact,
            text,
            source: Source {
                label: "You said so in the morning call on 21 December.",
                url: None,
                date: SAID,
            },
            by: None,
            scope,
            side: Side::Work,
        }
    }

    impl Office {
        async fn keep(&mut self, text: &str, scope: &Scope) -> MemoryId {
            let new = fact(text, scope);
            memory::remember(&mut self.work, new)
                .await
                .unwrap()
                .unwrap()
        }

        /// What an agent is given, by its words.
        async fn given(&mut self, agent: AgentId) -> Vec<String> {
            let all = memory::for_agent(&mut self.work, agent).await.unwrap();
            let mut all: Vec<_> = all.into_iter().map(|one| one.text).collect();
            all.sort();
            all
        }
    }

    #[tokio::test]
    async fn a_memory_has_a_kind_a_source_a_date_and_who_may_use_it() {
        let mut office = office().await;
        let scope = Scope::Role("Manager".to_owned());
        let new = NewMemory {
            kind: Kind::Lesson,
            text: "Bookkeepers search, they do not scroll",
            source: Source {
                label: "From 30 days of social ads with no customers.",
                url: Some("https://example.com/report"),
                date: SAID,
            },
            by: Some(office.clara),
            scope: &scope,
            side: Side::Work,
        };
        let id = memory::remember(&mut office.work, new)
            .await
            .unwrap()
            .unwrap();
        let all = memory::all(&mut office.work).await.unwrap();
        assert_eq!(all.len(), 1);
        let one = &all[0];
        assert_eq!((one.id, one.kind), (id, Kind::Lesson));
        assert_eq!(one.text, "Bookkeepers search, they do not scroll");
        assert_eq!(
            one.source_label,
            "From 30 days of social ads with no customers."
        );
        assert_eq!(
            one.source_url.as_deref(),
            Some("https://example.com/report")
        );
        assert_eq!((one.source_date, one.by), (SAID, Some(office.clara)));
        assert_eq!(one.scope, scope);
    }

    #[tokio::test]
    async fn an_agent_gets_only_what_applies_to_it() {
        let mut office = office().await;
        let (business, clara) = (office.business, office.clara);
        office.keep("for all", &Scope::All).await;
        office.keep("for clara", &Scope::Agent(clara)).await;
        office
            .keep("for invoice check", &Scope::Business(business))
            .await;
        // However the owner writes the role.
        office
            .keep("for managers", &Scope::Role(" manager ".to_owned()))
            .await;
        assert_eq!(
            office.given(office.clara).await,
            ["for all", "for clara", "for invoice check"]
        );
        assert_eq!(
            office.given(office.maya).await,
            ["for all", "for invoice check", "for managers"]
        );
        assert_eq!(
            office.given(office.oliver).await,
            ["for all", "for managers"]
        );
        assert_eq!(office.given(office.victoria).await, ["for all"]);
        assert_eq!(memory::all(&mut office.work).await.unwrap().len(), 4);
    }

    #[tokio::test]
    async fn neither_of_two_facts_that_disagree_is_given_until_the_owner_settles_it() {
        let mut office = office().await;
        let weeks = office
            .keep("App store review takes three weeks", &Scope::All)
            .await;
        let day = office
            .keep("App store review takes about one day", &Scope::All)
            .await;
        office.keep("Buyers read English", &Scope::All).await;
        assert_eq!(office.given(office.clara).await.len(), 3);

        assert!(
            memory::disagree(&mut office.work, day, weeks)
                .await
                .unwrap()
        );
        // Once is enough, from either side.
        assert!(
            memory::disagree(&mut office.work, weeks, day)
                .await
                .unwrap()
        );
        assert_eq!(office.given(office.clara).await, ["Buyers read English"]);
        let pairs = memory::conflicts(&mut office.work).await.unwrap();
        let pairs: Vec<_> = pairs
            .iter()
            .map(|(one, other)| (one.id, other.id))
            .collect();
        assert_eq!(pairs, [(weeks, day)]);

        // "This one is right" lets the other go, for seven days.
        assert!(memory::is_right(&mut office.work, day, NOW).await.unwrap());
        assert_eq!(
            office.given(office.clara).await,
            [
                "App store review takes about one day",
                "Buyers read English"
            ]
        );
        assert!(
            memory::conflicts(&mut office.work)
                .await
                .unwrap()
                .is_empty()
        );

        // Whoever brings it back has the question again.
        let back = memory::restore(&mut office.work, weeks, NOW).await.unwrap();
        assert_eq!(back, Restored::Back);
        assert_eq!(office.given(office.clara).await, ["Buyers read English"]);
        assert_eq!(memory::conflicts(&mut office.work).await.unwrap().len(), 1);

        // "Both are right" once they are corrected.
        let words = "Apple takes three weeks to review an app";
        assert!(
            memory::correct(&mut office.work, weeks, words, None, NOW)
                .await
                .unwrap()
        );
        assert_eq!(office.given(office.clara).await, ["Buyers read English"]);
        assert!(
            memory::both_are_right(&mut office.work, weeks, day)
                .await
                .unwrap()
        );
        assert_eq!(office.given(office.clara).await.len(), 3);
        assert!(
            memory::conflicts(&mut office.work)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn three_facts_can_all_disagree() {
        let mut office = office().await;
        let mut all = Vec::new();
        for text in ["one day", "one week", "three weeks"] {
            all.push(office.keep(text, &Scope::All).await);
        }
        for (one, other) in [(2, 0), (2, 1), (1, 0)] {
            assert!(
                memory::disagree(&mut office.work, all[one], all[other])
                    .await
                    .unwrap()
            );
        }
        assert_eq!(memory::conflicts(&mut office.work).await.unwrap().len(), 3);
        assert!(office.given(office.clara).await.is_empty());
        assert!(
            memory::is_right(&mut office.work, all[1], NOW)
                .await
                .unwrap()
        );
        assert_eq!(office.given(office.clara).await, ["one week"]);
    }

    #[tokio::test]
    async fn a_fact_does_not_disagree_with_itself_or_with_nothing() {
        let mut office = office().await;
        let one = office.keep("One", &Scope::All).await;
        let gone = office.keep("Two", &Scope::All).await;
        assert!(memory::delete(&mut office.work, gone, NOW).await.unwrap());
        let nowhere = MemoryId::from(uuid::Uuid::nil());
        for other in [one, gone, nowhere] {
            assert!(
                !memory::disagree(&mut office.work, one, other)
                    .await
                    .unwrap()
            );
        }
        assert_eq!(office.given(office.clara).await, ["One"]);
    }

    #[tokio::test]
    async fn correcting_keeps_the_history() {
        let mut office = office().await;
        let id = office.keep("Review takes three weeks", &Scope::All).await;
        let (clara, later) = (office.clara, NOW + Duration::hours(1));
        for (words, by, at) in [
            ("Apple takes three weeks", None, NOW),
            (
                "Apple takes three weeks, Google one day",
                Some(clara),
                later,
            ),
        ] {
            assert!(
                memory::correct(&mut office.work, id, words, by, at)
                    .await
                    .unwrap()
            );
        }
        // The same words again are no change.
        let same = "Apple takes three weeks, Google one day";
        assert!(
            memory::correct(&mut office.work, id, same, None, later)
                .await
                .unwrap()
        );
        assert_eq!(office.given(office.oliver).await, [same]);
        let before = memory::history(&mut office.work, id).await.unwrap();
        let before: Vec<_> = before
            .iter()
            .map(|one| (one.text.as_str(), one.changed_at, one.changed_by))
            .collect();
        assert_eq!(
            before,
            [
                ("Apple takes three weeks", later, Some(clara)),
                ("Review takes three weeks", NOW, None),
            ]
        );
    }

    #[tokio::test]
    async fn no_wording_is_lost_past_the_program_either() {
        let mut office = office().await;
        let id = office.keep("Review takes three weeks", &Scope::All).await;
        assert!(
            memory::correct(&mut office.work, id, "Three weeks", None, NOW)
                .await
                .unwrap()
        );
        for statement in [
            "update app.memory set text = 'Something else'",
            "update app.memory set text = 'Something else', changed_at = now()",
            "delete from app.memory",
            "update app.memory set source_label = 'Nobody'",
            "update app.memory_history set text = 'Never said'",
            "delete from app.memory_history",
            "update app.memory set deleted_at = now()",
            "update app.memory set deleted_at = now(), undo_until = now() + interval '30 days'",
        ] {
            sqlx::query("savepoint before")
                .execute(office.work.connection())
                .await
                .unwrap();
            let refused = sqlx::query(statement)
                .execute(office.work.connection())
                .await;
            assert!(refused.is_err(), "{statement}");
            sqlx::query("rollback to before")
                .execute(office.work.connection())
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn r08_a_deleted_memory_comes_back_for_seven_days_and_not_after() {
        let mut office = office().await;
        let id = office
            .keep("App store review takes three weeks", &Scope::All)
            .await;
        let end = NOW + Duration::days(7);
        let almost = end - Duration::milliseconds(1);
        assert!(memory::delete(&mut office.work, id, NOW).await.unwrap());
        // Agents stop using it at once, and a second press does not begin the week again.
        assert!(office.given(office.clara).await.is_empty());
        assert!(memory::all(&mut office.work).await.unwrap().is_empty());
        assert!(!memory::delete(&mut office.work, id, almost).await.unwrap());
        assert!(
            !memory::correct(&mut office.work, id, "Else", None, NOW)
                .await
                .unwrap()
        );

        let restore = memory::restore(&mut office.work, id, almost).await.unwrap();
        assert_eq!(restore, Restored::Back);
        assert_eq!(office.given(office.clara).await.len(), 1);
        // It is there, so there is nothing to bring back.
        let again = memory::restore(&mut office.work, id, almost).await.unwrap();
        assert_eq!(again, Restored::NotDeleted);

        assert!(memory::delete(&mut office.work, id, NOW).await.unwrap());
        let late = memory::restore(&mut office.work, id, end).await.unwrap();
        assert_eq!(late, Restored::TooLate);
        assert!(office.given(office.clara).await.is_empty());
    }

    #[tokio::test]
    async fn r14_nothing_from_the_private_side_is_stored() {
        let mut office = office().await;
        let private = NewMemory {
            side: Side::Private,
            ..fact("The dentist is on Friday", &Scope::All)
        };
        let kept = memory::remember(&mut office.work, private).await.unwrap();
        assert_eq!(kept, None);
        let rows: i64 = sqlx::query_scalar(
            "select (select count(*) from app.memory) + (select count(*) from app.memory_history)",
        )
        .fetch_one(office.work.connection())
        .await
        .unwrap();
        assert_eq!(rows, 0);
    }

    #[tokio::test]
    async fn another_workspace_remembers_nothing_of_this() {
        let mut office = office().await;
        office.keep("Ours", &Scope::All).await;
        let Office {
            work, _database, ..
        } = office;
        work.commit().await.unwrap();
        let other = _database.store().create_workspace("Two").await.unwrap();
        let mut work = _database.store().begin(other).await.unwrap();
        assert!(memory::all(&mut work).await.unwrap().is_empty());
    }
}
