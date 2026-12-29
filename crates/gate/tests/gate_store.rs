//! Questions, approvals and the log against a real Postgres.
#![allow(clippy::unwrap_used)]

/// In a module, so that `just test-one gate_store` finds them.
mod gate_store {
    use growthos_domain::gate::{Act, MoneyAct, Permission};
    use growthos_domain::{ActionId, BudgetId, Currency, MemberId, Money, QuestionId, WorkspaceId};
    use growthos_gate::{
        Action, Always, AlwaysFor, Answer, Deadline, Decided, Ending, Error, Filter, NewQuestion,
        NoAnswer, Outcome, Prepared, Proof, Proposer, Scope, Step, answer, end_rule, propose,
        rules_given, start,
    };
    use growthos_runtime::records::{self, NewAgent, NewBusiness, NewTeam, Running, Stage};
    use growthos_store::Store;
    use growthos_store::testing::TestDatabase;
    use serde::{Deserialize, Serialize};
    use sqlx::{AssertSqlSafe, Connection, PgConnection};
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    const NOW: OffsetDateTime = datetime!(2026-12-25 08:15 UTC);
    const YES: Answer = Answer::Yes { always: false };
    const ALWAYS: Answer = Answer::Yes { always: true };

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    /// Makes a type of action from what the policy needs to know about it.
    macro_rules! action {
        ($name:ident { $($field:ident: $type:ty),* }, $kind:literal, $reversible:literal,
         |$this:ident| $act:expr, $cost:expr) => {
            #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
            struct $name { $($field: $type),* }

            impl Action for $name {
                const KIND: &'static str = $kind;
        const REVERSIBLE: bool = $reversible;
                fn act(&self) -> Act { let $this = self; let _ = $this; $act }
                fn cost(&self) -> Money { let $this = self; let _ = $this; $cost }
            }
        };
    }

    action!(
        Pay {
            to: String,
            cents: i64
        },
        "pay",
        false,
        |_a| Act::Money(MoneyAct::Pay),
        eur(_a.cents)
    );
    action!(
        Note { text: String },
        "note",
        true,
        |_a| Act::Ordinary("note".to_owned()),
        eur(0)
    );
    action!(
        Ask { cents: i64 },
        "ask_a_model",
        true,
        |_a| Act::Ordinary("ask_a_model".to_owned()),
        eur(_a.cents)
    );
    action!(
        Post { text: String },
        "post",
        false,
        |_a| Act::Publish,
        eur(0)
    );
    action!(
        Move {
            budget: Uuid,
            cents: i64
        },
        "move",
        true,
        |a| Act::Money(MoneyAct::MoveInside {
            budget: a.budget.into(),
            amount: eur(a.cents),
        }),
        eur(0)
    );
    action!(
        Raise {
            budget: Uuid,
            cents: i64
        },
        "raise",
        true,
        |a| Act::Money(MoneyAct::RaiseBudget {
            budget: a.budget.into(),
        }),
        eur(a.cents)
    );
    // What a careless change of the program could do to `Pay`.
    action!(
        FreePay {
            to: String,
            cents: i64
        },
        "pay",
        false,
        |_a| Act::Ordinary("pay".to_owned()),
        eur(0)
    );
    action!(
        ShortPay { to: String },
        "pay",
        false,
        |_a| Act::Money(MoneyAct::Pay),
        eur(4_900)
    );
    action!(
        NumberPay { to: i64 },
        "pay",
        false,
        |_a| Act::Money(MoneyAct::Pay),
        eur(4_900)
    );
    action!(
        TwoCurrencies {},
        "move",
        true,
        |_a| Act::Money(MoneyAct::MoveInside {
            budget: Uuid::nil().into(),
            amount: Money {
                cents: 1,
                currency: Currency::parse("USD").unwrap(),
            },
        }),
        eur(0)
    );
    action!(
        TwoKinds {},
        "one",
        true,
        |_a| Act::Ordinary("two".to_owned()),
        eur(0)
    );

    fn pay() -> Pay {
        Pay {
            to: "Printer".to_owned(),
            cents: 4_900,
        }
    }

    fn raise(cents: i64) -> Raise {
        Raise {
            budget: Uuid::nil(),
            cents,
        }
    }

    fn note() -> Note {
        Note {
            text: "Hello".to_owned(),
        }
    }

    const STEPS: [Step<'static>; 1] = [Step {
        text: "Pay the printer",
        who: "Clara, next",
    }];
    const PROOF: [Proof<'static>; 2] = [
        Proof {
            label: "The bill",
            url: "https://example.com/bill",
            fetched_at: datetime!(2026-12-25 07:40 UTC),
        },
        Proof {
            label: "The order",
            url: "https://example.com/order",
            fetched_at: datetime!(2026-12-25 07:41 UTC),
        },
    ];

    fn question() -> NewQuestion<'static> {
        NewQuestion {
            question: "Pay the printer €49?",
            recommendation: "Pay it today.",
            why: "The cards arrived.",
            cost: "€49, once.",
            yes: "Pay €49",
            no: "Keep it",
            after_yes: Decided {
                short: "The printer is paid",
                text: "The printer is paid. Clara starts now.",
            },
            after_no: Decided {
                short: "The printer is not paid",
                text: "The printer is not paid.",
            },
            last_time: None,
            no_answer: NoAnswer {
                text: "Nothing is paid.",
                then: None,
            },
            deadline: Deadline::At(NOW + Duration::hours(2)),
            starts_at: None,
            filter: Some(Filter::Money),
            plan: &STEPS,
            proof: &PROOF,
            always: None,
        }
    }

    /// A workspace with its owner and one agent.
    struct Office {
        database: TestDatabase,
        workspace: WorkspaceId,
        owner: MemberId,
        clara: Proposer,
    }

    async fn office() -> Office {
        let database = TestDatabase::new().await;
        let (workspace, owner, clara) = people(database.store()).await;
        Office {
            database,
            workspace,
            owner,
            clara,
        }
    }

    async fn people(store: &Store) -> (WorkspaceId, MemberId, Proposer) {
        let workspace = store.create_workspace("One").await.unwrap();
        let mut work = store.begin(workspace).await.unwrap();
        let owner = Uuid::now_v7();
        sqlx::query("insert into app.members (id, email, role) values ($1, $2, 'owner')")
            .bind(owner)
            .bind(format!("{owner}@example.com"))
            .execute(work.connection())
            .await
            .unwrap();
        let business = NewBusiness {
            industry: None,
            name: "Invoice check",
            stage: Stage::Selling,
            running: Running::Fully,
            health: None,
        };
        let business = records::add_business(&mut work, business).await.unwrap();
        let team = NewTeam {
            business: Some(business),
            name: "Marketing",
            note: None,
            health: None,
            budget: eur(45_000),
        };
        let team = records::add_team(&mut work, team).await.unwrap();
        let agent = NewAgent {
            team,
            name: "Clara",
            role: "Ads manager",
            permission: Permission::Act,
            reports_to: None,
            checker: None,
            monthly_limit: eur(5_000),
        };
        let agent = records::add_agent(&mut work, agent, NOW).await.unwrap();
        work.commit().await.unwrap();
        let clara = Proposer {
            agent,
            team,
            role: "Ads manager".to_owned(),
            business: Some(business),
            permission: Permission::Act,
        };
        (workspace, owner.into(), clara)
    }

    impl Office {
        fn store(&self) -> &Store {
            self.database.store()
        }

        async fn try_propose<A: Action>(
            &self,
            action: &A,
            key: &str,
            question: Option<&NewQuestion<'_>>,
            now: OffsetDateTime,
        ) -> Result<Outcome, Error> {
            self.propose_as(&self.clara, action, key, question, now)
                .await
        }

        async fn propose_as<A: Action>(
            &self,
            proposer: &Proposer,
            action: &A,
            key: &str,
            question: Option<&NewQuestion<'_>>,
            now: OffsetDateTime,
        ) -> Result<Outcome, Error> {
            let mut work = self.store().begin(self.workspace).await?;
            let outcome = propose(&mut work, proposer, action, key, question, now).await?;
            work.commit().await?;
            Ok(outcome)
        }

        async fn asked<A: Action>(
            &self,
            action: &A,
            key: &str,
            question: &NewQuestion<'_>,
        ) -> (ActionId, QuestionId) {
            let outcome = self.try_propose(action, key, Some(question), NOW).await;
            let Ok(Outcome::Asked(action, question)) = outcome else {
                unreachable!("it was not asked: {outcome:?}")
            };
            (action, question)
        }

        async fn answer(
            &self,
            question: QuestionId,
            said: Answer,
            now: OffsetDateTime,
        ) -> Result<Outcome, Error> {
            let mut work = self.store().begin(self.workspace).await?;
            let outcome = answer(&mut work, question, self.owner, said, now).await?;
            work.commit().await?;
            Ok(outcome)
        }

        async fn start<A: Action>(&self, id: ActionId, now: OffsetDateTime) -> Result<A, Error> {
            Ok(start(self.store(), self.workspace, id, now)
                .await?
                .into_action())
        }

        /// Runs a command as the owner of the database, whom nothing but a trigger stops.
        async fn tamper(&self, command: &str) -> Result<u64, sqlx::Error> {
            let mut connection = PgConnection::connect(&self.database.url()).await?;
            let done = sqlx::raw_sql(AssertSqlSafe(command.to_owned()))
                .execute(&mut connection)
                .await?;
            Ok(done.rows_affected())
        }

        async fn count(&self, table: &str) -> i64 {
            let mut work = self.store().begin(self.workspace).await.unwrap();
            sqlx::query_scalar(AssertSqlSafe(format!("select count(*) from app.{table}")))
                .fetch_one(work.connection())
                .await
                .unwrap()
        }

        async fn log(&self, action: ActionId) -> Vec<(String, String)> {
            let mut work = self.store().begin(self.workspace).await.unwrap();
            sqlx::query_as(
                "select actor, event from app.audit_log where action_id = $1 order by id",
            )
            .bind(Uuid::from(action))
            .fetch_all(work.connection())
            .await
            .unwrap()
        }
    }

    /// The constraint that refused, so that a test cannot pass for another reason.
    fn refused_by<T: std::fmt::Debug>(result: Result<T, Error>) -> String {
        match result {
            Err(Error::Store(growthos_store::Error::Database(error))) => error
                .into_database_error()
                .and_then(|error| error.constraint().map(str::to_owned))
                .unwrap_or_default(),
            other => format!("{other:?}"),
        }
    }

    fn log(events: &[(&str, &str)]) -> Vec<(String, String)> {
        events
            .iter()
            .map(|(actor, event)| ((*actor).to_owned(), (*event).to_owned()))
            .collect()
    }

    #[tokio::test]
    async fn r04_a_yes_lets_exactly_what_was_shown_run_once() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), "one", &question()).await;
        let later = NOW + Duration::minutes(30);
        assert!(matches!(
            office.start::<Pay>(action, later).await,
            Err(Error::NotApproved)
        ));
        assert_eq!(
            office.answer(question, YES, NOW).await.unwrap(),
            Outcome::Approved(action)
        );
        assert_eq!(office.start::<Pay>(action, later).await.unwrap(), pay());
        assert!(matches!(
            office.start::<Pay>(action, later).await,
            Err(Error::NotApproved)
        ));
        assert_eq!(
            office.log(action).await,
            log(&[
                ("agent", "proposed"),
                ("system", "decided"),
                ("agent", "asked"),
                ("owner", "approved"),
                ("system", "started"),
            ])
        );
        assert_eq!(office.count("approvals").await, 1);
    }

    #[tokio::test]
    async fn r04_a_no_lets_nothing_run() {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let (action, question) = office.asked(&pay(), "one", &asks).await;
        assert_eq!(
            office.answer(question, Answer::No, NOW).await.unwrap(),
            Outcome::Refused(action)
        );
        assert!(matches!(
            office.start::<Pay>(action, NOW + Duration::hours(1)).await,
            Err(Error::NotApproved)
        ));
        // A second answer changes nothing, not even a yes.
        assert!(matches!(
            office.answer(question, YES, NOW).await,
            Err(Error::NotOpen)
        ));
        assert_eq!(office.count("approvals").await, 0);
        // What happens with no answer does not happen either.
        assert_eq!(office.count("actions where state = 'refused'").await, 2);
        assert_eq!(
            office.log(action).await.last(),
            log(&[("owner", "declined")]).last()
        );
    }

    #[tokio::test]
    async fn r04_what_an_agent_may_do_alone_is_approved_and_logged_too() {
        let office = office().await;
        let outcome = office.try_propose(&note(), "one", None, NOW).await.unwrap();
        let Outcome::Approved(action) = outcome else {
            unreachable!("{outcome:?}")
        };
        assert_eq!(office.start::<Note>(action, NOW).await.unwrap(), note());
        assert_eq!(
            office.log(action).await,
            log(&[
                ("agent", "proposed"),
                ("system", "decided"),
                ("system", "approved"),
                ("system", "started"),
            ])
        );
    }

    /// Two workers may get the same job. Only one of them may run it.
    #[tokio::test]
    async fn r04_of_two_starts_at_once_one_gets_the_action() {
        let office = office().await;
        let outcome = office.try_propose(&note(), "one", None, NOW).await.unwrap();
        let Outcome::Approved(action) = outcome else {
            unreachable!("{outcome:?}")
        };
        let (one, two) = tokio::join!(
            office.start::<Note>(action, NOW),
            office.start::<Note>(action, NOW)
        );
        assert_eq!(usize::from(one.is_ok()) + usize::from(two.is_ok()), 1);
    }

    #[tokio::test]
    async fn r04_a_yes_counts_only_at_its_time() {
        let office = office().await;
        let start = NOW + Duration::days(3);
        let cases = [
            // What cannot be taken back waits until the owner can no longer undo the yes.
            (false, None, Duration::minutes(10), Duration::hours(24)),
            (true, None, Duration::ZERO, Duration::hours(24)),
            // The question named a time.
            (
                false,
                Some(start),
                Duration::days(3),
                Duration::days(3) + Duration::hours(24),
            ),
        ];
        for (number, (reversible, starts_at, first, end)) in cases.into_iter().enumerate() {
            let asks = NewQuestion {
                starts_at,
                ..question()
            };
            let key = number.to_string();
            let (action, question) = if reversible {
                office.asked(&raise(1), &key, &asks).await
            } else {
                office.asked(&pay(), &key, &asks).await
            };
            office.answer(question, YES, NOW).await.unwrap();
            let try_at = async |at| {
                if reversible {
                    office.start::<Raise>(action, at).await.map(|_| ())
                } else {
                    office.start::<Pay>(action, at).await.map(|_| ())
                }
            };
            let moment = Duration::microseconds(1);
            assert!(matches!(
                try_at(NOW + first - moment).await,
                Err(Error::TooEarly)
            ));
            assert!(matches!(try_at(NOW + end).await, Err(Error::TooLate)));
            assert!(try_at(NOW + first).await.is_ok(), "case {number}");
        }
    }

    #[tokio::test]
    async fn r01_what_needs_a_yes_is_never_approved_without_one() {
        let office = office().await;
        let refused = [
            office.try_propose(&pay(), "one", None, NOW).await,
            // It is ordinary, but it costs money.
            office
                .try_propose(&Ask { cents: 1 }, "two", None, NOW)
                .await,
        ];
        for refused in refused {
            assert!(matches!(refused, Err(Error::NoQuestion)), "{refused:?}");
        }
        assert_eq!(office.count("actions").await, 0);
        let free = office
            .try_propose(&Ask { cents: 0 }, "two", None, NOW)
            .await;
        assert!(matches!(free, Ok(Outcome::Approved(_))));
    }

    #[tokio::test]
    async fn r06_a_question_without_one_of_its_parts_cannot_be_stored() {
        let office = office().await;
        for blank in [" ", "\n", "\t", "\u{a0}", "\u{200b}", "..."] {
            for (without, part) in [
                (
                    NewQuestion {
                        question: blank,
                        ..question()
                    },
                    "question",
                ),
                (
                    NewQuestion {
                        recommendation: blank,
                        ..question()
                    },
                    "recommendation",
                ),
                (
                    NewQuestion {
                        why: blank,
                        ..question()
                    },
                    "why",
                ),
                (
                    NewQuestion {
                        cost: blank,
                        ..question()
                    },
                    "cost_text",
                ),
                (
                    NewQuestion {
                        yes: blank,
                        ..question()
                    },
                    "yes_label",
                ),
                (
                    NewQuestion {
                        no: blank,
                        ..question()
                    },
                    "no_label",
                ),
                (
                    NewQuestion {
                        no_answer: NoAnswer {
                            text: blank,
                            then: None,
                        },
                        ..question()
                    },
                    "if_no_answer",
                ),
            ] {
                let refused = office.try_propose(&pay(), "one", Some(&without), NOW).await;
                assert_eq!(
                    refused_by(refused),
                    format!("questions_{part}_check"),
                    "{blank:?}"
                );
            }
        }
        assert_eq!(office.count("actions").await, 0);
        // One letter of any language is enough.
        for (key, yes) in [("a", "Ä"), ("b", "是"), ("c", "7")] {
            office
                .asked(&pay(), key, &NewQuestion { yes, ..question() })
                .await;
        }
        // Past every check of the program, the table still wants each of them.
        let (_, id) = office.asked(&pay(), "one", &question()).await;
        let id = Uuid::from(id);
        for part in [
            "question",
            "recommendation",
            "why",
            "cost_text",
            "yes_label",
            "no_label",
            "if_no_answer",
            "no_deadline",
        ] {
            let command = format!("update app.questions set {part} = null where id = '{id}'");
            let error = office.tamper(&command).await.unwrap_err();
            assert!(error.to_string().contains("not-null"), "{part}: {error}");
        }
        for gap in ["expires_at = null", "no_deadline = true"] {
            let command = format!("update app.questions set {gap} where id = '{id}'");
            assert!(office.tamper(&command).await.is_err(), "{gap}");
        }
    }

    #[tokio::test]
    async fn r06_no_deadline_is_said_and_a_deadline_ends_the_question() {
        let office = office().await;
        let (_, first) = office.asked(&pay(), "one", &question()).await;
        let end = NOW + Duration::hours(2);
        assert!(matches!(
            office.answer(first, YES, end).await,
            Err(Error::Expired)
        ));
        let before = end - Duration::microseconds(1);
        assert!(office.answer(first, YES, before).await.is_ok());
        let asks = NewQuestion {
            deadline: Deadline::None,
            ..question()
        };
        let (_, second) = office.asked(&pay(), "two", &asks).await;
        let much_later = NOW + Duration::days(400);
        assert!(office.answer(second, YES, much_later).await.is_ok());
        let asks = NewQuestion {
            deadline: Deadline::At(NOW),
            ..question()
        };
        assert!(
            office
                .try_propose(&pay(), "three", Some(&asks), NOW)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn r06_what_happens_with_no_answer_never_needs_a_yes() {
        let office = office().await;
        let with = |then: Prepared| {
            let mut asks = question();
            asks.no_answer.then = Some(then);
            asks
        };
        let careful = Proposer {
            permission: Permission::Ask,
            ..office.clara.clone()
        };
        let ordinary = with(Prepared::new(&note()).unwrap());
        for (proposer, asks) in [
            (&office.clara, with(Prepared::new(&pay()).unwrap())),
            (
                &office.clara,
                with(Prepared::new(&Ask { cents: 1 }).unwrap()),
            ),
            // This agent asks before everything.
            (&careful, ordinary.clone()),
        ] {
            let refused = office
                .propose_as(proposer, &pay(), "one", Some(&asks), NOW)
                .await;
            assert!(
                matches!(refused, Err(Error::DefaultNeedsYes)),
                "{refused:?}"
            );
        }
        assert_eq!(office.count("actions").await, 0);
        office.asked(&pay(), "one", &ordinary).await;
        assert_eq!(office.count("actions where state = 'proposed'").await, 1);
        assert_eq!(office.count("approvals").await, 0);
    }

    /// Changed by someone who can do anything to the tables. Every part of what was shown counts.
    #[tokio::test]
    async fn r04_what_was_changed_after_it_was_shown_needs_a_new_question() {
        let office = office().await;
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        asks.last_time = Some("On 3 December you said yes.");
        asks.always = Some(Always {
            text: "Move up to €150 a month.",
            scope: AlwaysFor::Agent,
            moves: Some((BudgetId::from(Uuid::nil()), eur(15_000))),
        });
        asks.starts_at = Some(NOW);
        let other = Uuid::now_v7();
        for (number, change) in [
            r#"actions set payload = '{"budget":"00000000-0000-0000-0000-000000000000","cents":4901}' where kind = 'raise'"#,
            // The same for a program that reads it, but not what was hashed.
            r#"actions set payload = '{"cents":4900,"budget":"00000000-0000-0000-0000-000000000000"}' where kind = 'raise'"#,
            "actions set cost_cents = 1 where kind = 'raise'",
            "actions set currency = 'USD' where kind = 'raise'",
            "actions set class = 'other', budget_id = null where kind = 'raise'",
            "actions set kind = 'note' where kind = 'raise'",
            &format!("actions set budget_id = '{other}' where kind = 'raise'"),
            "actions set role = 'Manager' where kind = 'raise'",
            "actions set business_id = null where kind = 'raise'",
            "actions set reversible = false where kind = 'raise'",
            r#"actions set payload = '{"text":"Bye"}' where kind = 'note'"#,
            "questions set question = 'x'",
            "questions set recommendation = 'x'",
            "questions set why = 'x'",
            "questions set cost_text = 'x'",
            "questions set yes_label = 'x'",
            "questions set no_label = 'x'",
            "questions set yes_short = 'x'",
            "questions set yes_text = 'x'",
            "questions set no_short = 'x'",
            "questions set no_text = 'x'",
            "questions set last_time = 'x'",
            "questions set if_no_answer = 'x'",
            "questions set no_answer_action_id = null",
            "questions set expires_at = expires_at + interval '1 second'",
            "questions set starts_at = starts_at + interval '1 second'",
            "questions set filter = null",
            "questions set plan = '[]'",
            "questions set always_text = 'x'",
            "questions set always_scope = 'role'",
            &format!("questions set always_budget_id = '{other}'"),
            "questions set always_up_to_cents = 15001",
            "question_proof set label = 'x' where label = 'The bill'",
            "question_proof set url = 'x' where label = 'The bill'",
            "question_proof set fetched_at = now() where label = 'The bill'",
        ]
        .into_iter()
        .enumerate()
        {
            // Changed before the answer: the yes does not count.
            let (action, asked) = office.asked(&raise(4_900), &format!("a{number}"), &asks).await;
            assert!(
                office
                    .tamper(&format!("update app.{change}"))
                    .await
                    .unwrap()
                    > 0
            );
            let answered = office.answer(asked, YES, NOW).await;
            assert!(
                matches!(answered, Err(Error::Changed)),
                "{change}: {answered:?}"
            );
            office.clear(action).await;

            // Changed after the answer: it does not run.
            let (action, asked) = office.asked(&raise(4_900), &format!("b{number}"), &asks).await;
            office.answer(asked, YES, NOW).await.unwrap();
            assert!(
                office
                    .tamper(&format!("update app.{change}"))
                    .await
                    .unwrap()
                    > 0
            );
            let started = office.start::<Raise>(action, NOW + Duration::hours(1)).await;
            assert!(
                matches!(started, Err(Error::Changed)),
                "{change}: {started:?}"
            );
            office.clear(action).await;
        }
    }

    impl Office {
        /// Empties the tables, so that the next change finds one question again.
        async fn clear(&self, _: ActionId) {
            self.tamper(
                "set session_replication_role = replica;
                 delete from app.audit_log; delete from app.approvals; delete from app.standing_rules;
                 delete from app.question_proof; delete from app.questions; delete from app.actions",
            )
            .await
            .unwrap();
        }
    }

    /// The program itself cannot change what was shown, a yes, or how much a rule covers.
    #[tokio::test]
    async fn r04_the_program_may_change_only_how_far_an_action_is() {
        let office = office().await;
        let mut work = office.store().begin(office.workspace).await.unwrap();
        let allowed: Vec<String> = sqlx::query_scalar(
            "select table_name || '.' || column_name || ' ' || privilege_type
               from information_schema.column_privileges
              where grantee = 'growthos_app' and table_schema = 'app' and privilege_type = 'UPDATE'
                and table_name in ('actions', 'questions', 'question_proof', 'standing_rules',
                                   'approvals', 'audit_log')
              union all
             select table_name || ' ' || privilege_type from information_schema.table_privileges
              where grantee = 'growthos_app' and table_schema = 'app'
                and privilege_type in ('DELETE', 'TRUNCATE')
                and table_name in ('actions', 'questions', 'question_proof', 'standing_rules',
                                   'approvals', 'audit_log')
              order by 1",
        )
        .fetch_all(work.connection())
        .await
        .unwrap();
        assert_eq!(
            allowed,
            [
                "actions.finished_at UPDATE",
                "actions.ran_at UPDATE",
                "actions.refused_by_stop UPDATE",
                "actions.run_after UPDATE",
                "actions.state UPDATE",
                "approvals.taken_back_at UPDATE",
                "questions.answer UPDATE",
                "questions.answered_at UPDATE",
                "questions.answered_by UPDATE",
                "questions.replaced_at UPDATE",
                "questions.state UPDATE",
                "questions.undone_at UPDATE",
                "questions.undone_by UPDATE",
                "standing_rules.revoked_at UPDATE",
            ]
        );
    }

    /// The same words, but the program now thinks that a payment is free, ordinary or shorter.
    #[tokio::test]
    async fn r04_a_program_with_another_idea_of_the_action_does_not_get_it() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), "one", &question()).await;
        office.answer(question, YES, NOW).await.unwrap();
        let later = NOW + Duration::hours(1);
        assert!(matches!(
            office.start::<FreePay>(action, later).await,
            Err(Error::Changed)
        ));
        assert!(matches!(
            office.start::<ShortPay>(action, later).await,
            Err(Error::Changed)
        ));
        assert!(matches!(
            office.start::<Note>(action, later).await,
            Err(Error::Changed)
        ));
        assert_eq!(office.start::<Pay>(action, later).await.unwrap(), pay());
        let refused = office.try_propose(&TwoKinds {}, "two", None, NOW).await;
        assert!(matches!(refused, Err(Error::KindDiffers)));
        let refused = office
            .try_propose(&TwoCurrencies {}, "two", None, NOW)
            .await;
        assert!(matches!(refused, Err(Error::MixedCurrencies)));
    }

    #[tokio::test]
    async fn r04_the_audit_log_only_grows() {
        let office = office().await;
        office.asked(&pay(), "one", &question()).await;
        let before = office.count("audit_log").await;
        assert!(before > 0);
        for command in [
            "update app.audit_log set event = 'x'",
            "delete from app.audit_log",
            "truncate app.audit_log",
            "truncate app.audit_log cascade",
        ] {
            // By the owner of the database, past every right.
            let error = office.tamper(command).await.unwrap_err();
            assert!(
                error.to_string().contains("only grows"),
                "{command}: {error}"
            );
            let mut work = office.store().begin(office.workspace).await.unwrap();
            let error = sqlx::raw_sql(AssertSqlSafe(command.to_owned()))
                .execute(work.connection())
                .await
                .unwrap_err();
            assert!(
                error.to_string().contains("permission denied"),
                "{command}: {error}"
            );
        }
        assert_eq!(office.count("audit_log").await, before);
    }

    #[tokio::test]
    async fn an_action_that_is_proposed_twice_is_one_action() {
        let office = office().await;
        let asks = question();
        let first = office
            .try_propose(&pay(), "one", Some(&asks), NOW)
            .await
            .unwrap();
        let again = office
            .try_propose(&pay(), "one", Some(&asks), NOW)
            .await
            .unwrap();
        assert_eq!(first, again);
        assert_eq!(office.count("questions").await, 1);
        let other = Pay {
            cents: 4_901,
            ..pay()
        };
        let refused = office.try_propose(&other, "one", Some(&asks), NOW).await;
        assert!(matches!(refused, Err(Error::KeyReused)));
        // Nor is it the same when another agent proposes it.
        let other = Proposer {
            role: "Manager".to_owned(),
            ..office.clara.clone()
        };
        let refused = office
            .propose_as(&other, &pay(), "one", Some(&asks), NOW)
            .await;
        assert!(matches!(refused, Err(Error::KeyReused)));
        let Outcome::Asked(action, question) = first else {
            unreachable!("{first:?}")
        };
        office.answer(question, YES, NOW).await.unwrap();
        let again = office
            .try_propose(&pay(), "one", Some(&asks), NOW)
            .await
            .unwrap();
        assert_eq!(again, Outcome::Approved(action));
        assert_eq!(office.count("approvals").await, 1);
    }

    #[tokio::test]
    async fn d7_nothing_is_answered_or_started_from_another_workspace() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), "one", &question()).await;
        let (other, stranger, _) = people(office.store()).await;
        let mut work = office.store().begin(other).await.unwrap();
        let refused = answer(&mut work, question, stranger, YES, NOW).await;
        assert!(matches!(refused, Err(Error::Unknown)));
        drop(work);
        // Nor does someone from there have a say here.
        for said in [YES, Answer::No] {
            let mut work = office.store().begin(office.workspace).await.unwrap();
            let refused = answer(&mut work, question, stranger, said, NOW).await;
            assert_eq!(
                refused_by(refused),
                "questions_workspace_id_answered_by_fkey"
            );
        }
        office.answer(question, YES, NOW).await.unwrap();
        let later = NOW + Duration::hours(1);
        let refused = start::<Pay>(office.store(), other, action, later).await;
        assert!(matches!(refused, Err(Error::Unknown)));
        assert!(office.start::<Pay>(action, later).await.is_ok());
    }

    fn offer(scope: AlwaysFor, moves: Option<(BudgetId, Money)>) -> NewQuestion<'static> {
        NewQuestion {
            always: Some(Always {
                text: "Let Clara do this without asking.",
                scope,
                moves,
            }),
            last_time: Some("On 3 December you said yes."),
            ..question()
        }
    }

    /// Clara, when she has to ask about everything.
    fn careful(office: &Office) -> Proposer {
        Proposer {
            permission: Permission::Ask,
            ..office.clara.clone()
        }
    }

    #[tokio::test]
    async fn r05_always_is_offered_only_for_what_it_may_cover() {
        let office = office().await;
        let budget = BudgetId::from(Uuid::now_v7());
        let same = offer(AlwaysFor::Agent, None);
        let moves = offer(AlwaysFor::Agent, Some((budget, eur(15_000))));
        let usd = Money {
            cents: 1,
            currency: Currency::parse("USD").unwrap(),
        };
        let post = Post {
            text: "Hello".to_owned(),
        };
        let refused = [
            office.try_propose(&post, "one", Some(&same), NOW).await,
            office.try_propose(&post, "one", Some(&moves), NOW).await,
            office.try_propose(&pay(), "one", Some(&same), NOW).await,
            // Paying someone is not moving money in a budget, and another budget is another one.
            office.try_propose(&pay(), "one", Some(&moves), NOW).await,
            office
                .try_propose(&raise(1), "one", Some(&moves), NOW)
                .await,
            office
                .try_propose(&Ask { cents: 1 }, "one", Some(&same), NOW)
                .await,
            office
                .try_propose(&Ask { cents: 1 }, "one", Some(&moves), NOW)
                .await,
            office
                .try_propose(
                    &Raise {
                        budget: budget.into(),
                        cents: 1,
                    },
                    "one",
                    Some(&offer(AlwaysFor::Agent, Some((budget, usd)))),
                    NOW,
                )
                .await,
            office
                .try_propose(
                    &Raise {
                        budget: budget.into(),
                        cents: 1,
                    },
                    "one",
                    Some(&offer(AlwaysFor::Agent, Some((budget, eur(0))))),
                    NOW,
                )
                .await,
        ];
        for refused in refused {
            assert!(matches!(refused, Err(Error::NeverARule)), "{refused:?}");
        }
        // The first time is no repeat. The owner has to read what was decided the last time.
        for last_time in [None, Some(" ")] {
            let first = NewQuestion {
                last_time,
                ..offer(AlwaysFor::Agent, None)
            };
            let first = office
                .propose_as(&careful(&office), &note(), "one", Some(&first), NOW)
                .await;
            assert!(matches!(first, Err(Error::NeverARule)), "{first:?}");
        }
        let (_, asked) = office.asked(&pay(), "two", &question()).await;
        assert!(matches!(
            office.answer(asked, ALWAYS, NOW).await,
            Err(Error::NotOffered)
        ));
        assert_eq!(office.count("standing_rules").await, 0);
    }

    #[tokio::test]
    async fn r05_always_for_an_ordinary_action_counts_until_it_is_taken_back() {
        let office = office().await;
        let careful = careful(&office);
        for scope in [AlwaysFor::Agent, AlwaysFor::Business, AlwaysFor::Role] {
            let asks = offer(scope, None);
            let ask = async |key: &str| {
                office
                    .propose_as(&careful, &note(), key, Some(&asks), NOW)
                    .await
                    .unwrap()
            };
            let Outcome::Asked(_, asked) = ask(&format!("{scope:?} 1")).await else {
                unreachable!("there is no rule yet")
            };
            // A yes without the tick is for once.
            office.answer(asked, YES, NOW).await.unwrap();
            let Outcome::Asked(_, asked) = ask(&format!("{scope:?} 2")).await else {
                unreachable!("a yes counts once")
            };
            office.answer(asked, ALWAYS, NOW).await.unwrap();
            assert!(matches!(
                ask(&format!("{scope:?} 3")).await,
                Outcome::Approved(_)
            ));
            let mut work = office.store().begin(office.workspace).await.unwrap();
            let rules = rules_given(&mut work).await.unwrap();
            let [rule] = rules.as_slice() else {
                panic!("one rule counts: {rules:?}")
            };
            assert_eq!(rule.text, "Let Clara do this without asking.");
            assert_eq!((rule.asked_by, rule.made_at), (careful.agent, NOW));
            assert_eq!(
                rule.scope,
                match scope {
                    AlwaysFor::Agent => Scope::Agent(careful.agent),
                    AlwaysFor::Business => Scope::Business(careful.business.unwrap()),
                    AlwaysFor::Role => Scope::Role(careful.role.clone()),
                }
            );
            let ended = end_rule(&mut work, rule.id, office.owner, NOW).await;
            assert_eq!(ended.unwrap(), Ending::Ended(rule.clone()));
            assert_eq!(rules_given(&mut work).await.unwrap(), []);
            // A second window comes too late, and says nothing twice.
            let again = end_rule(&mut work, rule.id, office.owner, NOW).await;
            assert_eq!(again.unwrap(), Ending::Before);
            work.commit().await.unwrap();
            assert!(matches!(
                ask(&format!("{scope:?} 4")).await,
                Outcome::Asked(..)
            ));
        }
    }

    #[tokio::test]
    async fn r05_the_log_says_who_ended_which_rule() {
        let office = office().await;
        let budget = Uuid::now_v7();
        always_moves(&office, budget, AlwaysFor::Agent).await;
        let mut work = office.store().begin(office.workspace).await.unwrap();
        let nobody = end_rule(&mut work, Uuid::now_v7().into(), office.owner, NOW).await;
        assert!(matches!(nobody, Err(Error::Unknown)));
        let rule = rules_given(&mut work).await.unwrap().remove(0);
        end_rule(&mut work, rule.id, office.owner, NOW)
            .await
            .unwrap();
        end_rule(&mut work, rule.id, office.owner, NOW)
            .await
            .unwrap();
        let logged: Vec<(Option<Uuid>, serde_json::Value)> =
            sqlx::query_as("select actor_id, detail from app.audit_log where event = 'rule_ended'")
                .fetch_all(work.connection())
                .await
                .unwrap();
        let what = serde_json::json!({ "rule": Uuid::from(rule.id) });
        assert_eq!(logged, [(Some(office.owner.into()), what)]);
    }

    /// The owner says "Always do this" once more to the same thing. The last word counts, also when it is
    /// a smaller amount, and there is one rule to take back.
    #[tokio::test]
    async fn r05_a_new_rule_takes_the_place_of_the_one_for_the_same() {
        let office = office().await;
        let budget = Uuid::now_v7();
        always_moves(&office, budget, AlwaysFor::Agent).await;
        always_moves(&office, budget, AlwaysFor::Role).await;
        always_moves(&office, Uuid::now_v7(), AlwaysFor::Agent).await;
        let asks = NewQuestion {
            always: Some(Always {
                text: "Let Clara move up to €50 a month.",
                scope: AlwaysFor::Agent,
                moves: Some((budget.into(), eur(5_000))),
            }),
            ..offer(AlwaysFor::Agent, None)
        };
        let raise = Raise {
            budget,
            cents: 5_000,
        };
        let (_, asked) = office.asked(&raise, "smaller", &asks).await;
        office.answer(asked, ALWAYS, NOW).await.unwrap();
        let mut work = office.store().begin(office.workspace).await.unwrap();
        let rules = rules_given(&mut work).await.unwrap();
        // The one for the role and the one for another budget are something else.
        assert_eq!(rules.len(), 3);
        let of_clara: Vec<_> = rules
            .iter()
            .filter(|rule| rule.text.contains("€50"))
            .collect();
        assert_eq!(of_clara.len(), 1);
        let logged: i64 = sqlx::query_scalar(
            "select count(*) from app.audit_log where event = 'rule_ended' and actor = 'owner'",
        )
        .fetch_one(work.connection())
        .await
        .unwrap();
        assert_eq!(logged, 1);
        // With the one for the role gone too, the smaller amount is all that is left.
        let role = rules
            .iter()
            .find(|rule| matches!(rule.scope, Scope::Role(_)));
        end_rule(&mut work, role.unwrap().id, office.owner, NOW)
            .await
            .unwrap();
        work.commit().await.unwrap();
        assert_eq!(
            moves(&office, &office.clara, budget, 5_001, NOW).await,
            None
        );
        assert!(
            moves(&office, &office.clara, budget, 5_000, NOW)
                .await
                .is_some()
        );
    }

    /// Another workspace has rules of its own.
    #[tokio::test]
    async fn a_rule_of_another_workspace_is_not_there() {
        let office = office().await;
        always_moves(&office, Uuid::now_v7(), AlwaysFor::Agent).await;
        let mut work = office.store().begin(office.workspace).await.unwrap();
        let rule = rules_given(&mut work).await.unwrap().remove(0);
        drop(work);
        let (other, owner, _) = people(office.store()).await;
        let mut work = office.store().begin(other).await.unwrap();
        assert_eq!(rules_given(&mut work).await.unwrap(), []);
        let ended = end_rule(&mut work, rule.id, owner, NOW).await;
        assert!(matches!(ended, Err(Error::Unknown)));
    }

    /// Proposes to move money in a budget, and says whether it was approved without a question.
    async fn moves(
        office: &Office,
        proposer: &Proposer,
        budget: Uuid,
        cents: i64,
        now: OffsetDateTime,
    ) -> Option<ActionId> {
        let key = Uuid::now_v7().to_string();
        let asks = NewQuestion {
            deadline: Deadline::None,
            ..question()
        };
        let outcome = office
            .propose_as(proposer, &Move { budget, cents }, &key, Some(&asks), now)
            .await;
        match outcome.unwrap() {
            Outcome::Approved(action) => Some(action),
            Outcome::Asked(..) => None,
            Outcome::Refused(_) => unreachable!("nothing refuses"),
        }
    }

    async fn always_moves(office: &Office, budget: Uuid, scope: AlwaysFor) {
        let asks = offer(scope, Some((budget.into(), eur(15_000))));
        let key = Uuid::now_v7().to_string();
        let (_, asked) = office
            .asked(
                &Raise {
                    budget,
                    cents: 15_000,
                },
                &key,
                &asks,
            )
            .await;
        office.answer(asked, ALWAYS, NOW).await.unwrap();
    }

    #[tokio::test]
    async fn r05_what_rules_move_is_counted_for_the_whole_budget() {
        let office = office().await;
        let budget = Uuid::now_v7();
        let bruno = {
            let mut work = office.store().begin(office.workspace).await.unwrap();
            let agent = NewAgent {
                team: office.clara.team,
                name: "Bruno",
                role: "Ads manager",
                permission: Permission::Act,
                reports_to: None,
                checker: None,
                monthly_limit: eur(5_000),
            };
            let agent = records::add_agent(&mut work, agent, NOW).await.unwrap();
            work.commit().await.unwrap();
            Proposer {
                agent,
                ..office.clara.clone()
            }
        };
        always_moves(&office, budget, AlwaysFor::Agent).await;
        always_moves(&office, budget, AlwaysFor::Role).await;
        let first = moves(&office, &office.clara, budget, 10_000, NOW)
            .await
            .unwrap();
        // Of another agent, by another rule, and the first has not even run.
        assert!(moves(&office, &bruno, budget, 5_001, NOW).await.is_none());
        let second = moves(&office, &bruno, budget, 5_000, NOW).await.unwrap();
        assert!(
            moves(&office, &office.clara, budget, 1, NOW)
                .await
                .is_none()
        );
        // Another budget has no rule.
        assert!(
            moves(&office, &office.clara, Uuid::now_v7(), 1, NOW)
                .await
                .is_none()
        );

        let ran = NOW + Duration::minutes(10);
        office.start::<Move>(first, ran).await.unwrap();
        // Taking the rules back and making a new one does not start the month again.
        office
            .tamper("update app.standing_rules set revoked_at = now()")
            .await
            .unwrap();
        always_moves(&office, budget, AlwaysFor::Business).await;
        assert!(
            moves(&office, &office.clara, budget, 1, NOW)
                .await
                .is_none()
        );

        // What has not run counts for as long as it takes. What ran counts for a month.
        let month = ran + Duration::days(32);
        office
            .tamper("update app.actions set state = 'done' where ran_at is not null")
            .await
            .unwrap();
        let before = month - Duration::microseconds(1);
        assert!(
            moves(&office, &office.clara, budget, 1, before)
                .await
                .is_none()
        );
        assert!(
            moves(&office, &office.clara, budget, 10_001, month)
                .await
                .is_none()
        );
        assert!(
            moves(&office, &office.clara, budget, 10_000, month)
                .await
                .is_some()
        );
        // The rule that let it through is gone, so it is decided again before it runs.
        assert!(matches!(
            office.start::<Move>(second, ran).await,
            Err(Error::TooLate)
        ));
    }

    /// The month is about what rules let through, in this budget.
    #[tokio::test]
    async fn r05_other_budgets_and_the_owners_own_yes_do_not_count() {
        let office = office().await;
        let [budget, other] = [Uuid::now_v7(), Uuid::now_v7()];
        let own = Move {
            budget,
            cents: 90_000,
        };
        let (_, asked) = office.asked(&own, "one", &question()).await;
        office.answer(asked, YES, NOW).await.unwrap();
        always_moves(&office, budget, AlwaysFor::Agent).await;
        always_moves(&office, other, AlwaysFor::Agent).await;
        for budget in [budget, other] {
            let moved = moves(&office, &office.clara, budget, 15_000, NOW).await;
            assert!(moved.is_some());
        }
    }

    #[tokio::test]
    async fn r05_two_moves_at_once_do_not_pass_the_amount_together() {
        let office = office().await;
        let budget = Uuid::now_v7();
        always_moves(&office, budget, AlwaysFor::Agent).await;
        // The first is decided, but not saved yet.
        let mut work = office.store().begin(office.workspace).await.unwrap();
        let action = Move {
            budget,
            cents: 10_000,
        };
        let first = propose(&mut work, &office.clara, &action, "first", None, NOW).await;
        assert!(matches!(first, Ok(Outcome::Approved(_))));
        let second = moves(&office, &office.clara, budget, 10_000, NOW);
        let save = async {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            work.commit().await.unwrap();
        };
        let (second, ()) = tokio::join!(second, save);
        assert!(second.is_none());
    }

    /// October in Helsinki has an hour more than 31 days.
    #[tokio::test]
    async fn r05_the_longest_month_is_one_month() {
        let office = office().await;
        let budget = Uuid::now_v7();
        always_moves(&office, budget, AlwaysFor::Agent).await;
        let first = datetime!(2026-10-01 00:05 +3);
        let last = datetime!(2026-10-31 23:30 +2);
        office
            .tamper("update app.standing_rules set made_at = '2026-09-01'")
            .await
            .unwrap();
        let moved = moves(&office, &office.clara, budget, 15_000, first).await;
        office.start::<Move>(moved.unwrap(), first).await.unwrap();
        office
            .tamper("update app.actions set state = 'done' where ran_at is not null")
            .await
            .unwrap();
        assert!(
            moves(&office, &office.clara, budget, 15_000, last)
                .await
                .is_none()
        );
    }

    #[tokio::test]
    async fn r05_what_cannot_be_added_up_is_asked() {
        let office = office().await;
        let budget = Uuid::now_v7();
        always_moves(&office, budget, AlwaysFor::Agent).await;
        assert!(
            moves(&office, &office.clara, budget, 1, NOW)
                .await
                .is_some()
        );
        office
            .tamper("update app.actions set currency = 'USD' where kind = 'move'")
            .await
            .unwrap();
        assert!(
            moves(&office, &office.clara, budget, 1, NOW)
                .await
                .is_none()
        );
    }

    /// The owner has two windows open. The first answer is given, but not saved yet.
    #[tokio::test]
    async fn r04_of_two_answers_at_once_the_first_counts() {
        let office = office().await;
        for (key, first, second) in [("one", YES, Answer::No), ("two", Answer::No, YES)] {
            let (action, question) = office.asked(&pay(), key, &question()).await;
            let mut work = office.store().begin(office.workspace).await.unwrap();
            let outcome = answer(&mut work, question, office.owner, first, NOW)
                .await
                .unwrap();
            let save = async {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                work.commit().await.unwrap();
            };
            let (second, ()) = tokio::join!(office.answer(question, second, NOW), save);
            assert!(matches!(second, Err(Error::NotOpen)), "{second:?}");
            let ran = office.start::<Pay>(action, NOW + Duration::hours(1)).await;
            assert_eq!(ran.is_ok(), outcome == Outcome::Approved(action));
        }
    }

    /// Step 1.4 undoes an answer. The tables let it, and the first yes stays to be seen.
    #[tokio::test]
    async fn r08_a_yes_that_was_taken_back_can_be_given_again() {
        let office = office().await;
        let (action, question) = office.asked(&pay(), "one", &question()).await;
        office.answer(question, YES, NOW).await.unwrap();
        let mut work = office.store().begin(office.workspace).await.unwrap();
        for command in [
            "update app.approvals set taken_back_at = now()",
            "update app.questions
                set state = 'open', answer = null, answered_at = null, answered_by = null",
        ] {
            sqlx::query(command)
                .execute(work.connection())
                .await
                .unwrap();
        }
        work.commit().await.unwrap();
        let later = NOW + Duration::hours(1);
        assert!(matches!(
            office.start::<Pay>(action, later).await,
            Err(Error::NotApproved)
        ));
        office.answer(question, YES, NOW).await.unwrap();
        assert_eq!(office.count("approvals").await, 2);
        // What was taken back never counts again, and there are never two that count.
        let error = office
            .tamper("update app.approvals set taken_back_at = null")
            .await
            .unwrap_err();
        assert!(error.to_string().contains("stays taken back"), "{error}");
        let error = office
            .tamper(
                "set session_replication_role = replica;
                 update app.approvals set taken_back_at = null",
            )
            .await
            .unwrap_err();
        assert!(
            error.to_string().contains("approvals_one_counts"),
            "{error}"
        );
        assert!(office.start::<Pay>(action, later).await.is_ok());
    }

    /// A rule that covers it now may be taken back before the deadline, so it makes no difference.
    #[tokio::test]
    async fn r06_a_rule_makes_no_difference_to_what_happens_with_no_answer() {
        let office = office().await;
        let careful = Proposer {
            permission: Permission::Ask,
            ..office.clara.clone()
        };
        let asks = offer(AlwaysFor::Role, None);
        let asked = office
            .propose_as(&careful, &note(), "one", Some(&asks), NOW)
            .await;
        let Ok(Outcome::Asked(_, asked)) = asked else {
            unreachable!("{asked:?}")
        };
        office.answer(asked, ALWAYS, NOW).await.unwrap();
        let mut asks = question();
        asks.no_answer.then = Some(Prepared::new(&note()).unwrap());
        let refused = office
            .propose_as(&careful, &pay(), "two", Some(&asks), NOW)
            .await;
        assert!(matches!(refused, Err(Error::DefaultNeedsYes)));
        office.asked(&pay(), "two", &asks).await;
        // Without a deadline it would never happen, so it is not promised (F14).
        asks.deadline = Deadline::None;
        let refused = office.try_propose(&pay(), "three", Some(&asks), NOW).await;
        assert_eq!(refused_by(refused), "silence_has_a_deadline");
    }

    #[tokio::test]
    async fn r25_nothing_costs_less_than_zero() {
        let office = office().await;
        let less = Ask { cents: -1 };
        let refused = office
            .try_propose(&less, "one", Some(&question()), NOW)
            .await;
        assert_eq!(refused_by(refused), "actions_cost_cents_check");
    }

    #[tokio::test]
    async fn r19_an_error_does_not_repeat_what_is_in_the_action() {
        let office = office().await;
        let (action, asked) = office.asked(&pay(), "one", &question()).await;
        office.answer(asked, YES, NOW).await.unwrap();
        let error = office
            .start::<NumberPay>(action, NOW + Duration::hours(1))
            .await
            .unwrap_err();
        assert!(matches!(error, Error::Payload));
        let prepared = Prepared::new(&pay()).unwrap();
        for text in [error.to_string(), format!("{error:?} {prepared:?}")] {
            assert!(!text.contains("Printer"), "{text}");
        }
        // Postgres does not repeat a refused row either, because the tables have row security.
        let less = Pay { cents: -1, ..pay() };
        let refused = office
            .try_propose(&less, "two", Some(&question()), NOW)
            .await;
        let text = format!("{refused:?}");
        assert!(text.contains("actions_cost_cents_check"), "{text}");
        assert!(!text.contains("Printer"), "{text}");
    }

    #[tokio::test]
    async fn a_time_at_the_end_of_the_calendar_is_refused() {
        let office = office().await;
        let asks = NewQuestion {
            starts_at: Some(datetime!(9999-12-31 12:00 UTC)),
            ..question()
        };
        let (_, question) = office.asked(&pay(), "one", &asks).await;
        assert!(matches!(
            office.answer(question, YES, NOW).await,
            Err(Error::TooLate)
        ));
    }
}
