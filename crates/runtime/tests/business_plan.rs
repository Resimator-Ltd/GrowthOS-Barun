//! What a business wants to reach and what came of its work, against a real Postgres.
#![allow(clippy::unwrap_used)]

/// In a module, so that `just test-one business_plan` finds them.
mod business_plan {
    use growthos_domain::gate::Permission;
    use growthos_domain::{AgentId, BusinessId, Currency, Money, TaskId, TeamId, WorkspaceId};
    use growthos_runtime::plan::{self, Goal, Miss, NewGoal, Reached, Week};
    use growthos_runtime::records::{self, NewAgent, NewBusiness, NewTeam, Running, Stage};
    use growthos_runtime::tasks::{self, Change, NewStep, NewTask, Proof, State};
    use growthos_store::Work;
    use growthos_store::testing::TestDatabase;
    use time::macros::datetime;
    use time::{Duration, OffsetDateTime};
    use uuid::Uuid;

    /// Friday morning.
    const NOW: OffsetDateTime = datetime!(2026-12-25 08:15 UTC);
    /// The first moment of this Monday in Helsinki.
    const MONDAY: OffsetDateTime = datetime!(2026-12-20 22:00 UTC);
    const MOMENT: Duration = Duration::seconds(1);

    struct Office {
        work: Work,
        business: BusinessId,
        team: TeamId,
        clara: AgentId,
        /// Checks the work of Clara.
        maya: AgentId,
        database: TestDatabase,
        workspace: WorkspaceId,
    }

    const fn eur(cents: i64) -> Money {
        Money {
            cents,
            currency: Currency::EUR,
        }
    }

    async fn add_business(work: &mut Work, name: &str) -> (BusinessId, TeamId) {
        let new = NewBusiness {
            industry: None,
            name,
            stage: Stage::Selling,
            running: Running::Fully,
            health: None,
        };
        let business = records::add_business(work, new).await.unwrap();
        (business, add_team(work, Some(business)).await)
    }

    async fn add_team(work: &mut Work, business: Option<BusinessId>) -> TeamId {
        let new = NewTeam {
            business,
            name: "Marketing",
            note: None,
            health: None,
            budget: eur(0),
        };
        records::add_team(work, new).await.unwrap()
    }

    async fn hire(work: &mut Work, team: TeamId, checker: Option<AgentId>) -> AgentId {
        let new = NewAgent {
            team,
            name: "Clara",
            role: "Ads manager",
            permission: Permission::Ask,
            reports_to: None,
            checker,
            monthly_limit: eur(0),
        };
        records::add_agent(work, new, NOW).await.unwrap()
    }

    async fn office() -> Office {
        let database = TestDatabase::new().await;
        let workspace = database.store().create_workspace("One").await.unwrap();
        let mut work = database.store().begin(workspace).await.unwrap();
        let (business, team) = add_business(&mut work, "Invoice check").await;
        let maya = hire(&mut work, team, None).await;
        let clara = hire(&mut work, team, Some(maya)).await;
        Office {
            work,
            business,
            team,
            clara,
            maya,
            database,
            workspace,
        }
    }

    impl Office {
        fn goal<'a>(&self, text: &'a str, target: i32) -> NewGoal<'a> {
            NewGoal {
                business: self.business,
                team: None,
                text,
                target,
                by: None,
            }
        }

        async fn set(&mut self, new: NewGoal<'_>) {
            plan::set_goal(&mut self.work, new, NOW).await.unwrap();
        }

        async fn goals(&mut self) -> Vec<Goal> {
            plan::goals(&mut self.work, self.business).await.unwrap()
        }

        async fn start(&mut self, title: &str, at: OffsetDateTime) -> TaskId {
            let new = NewTask {
                agent: self.clara,
                business: Some(self.business),
                kind: "ads",
                title,
                why: "It is in the plan.",
                steps: &[NewStep {
                    text: "Do it",
                    who: "Clara",
                }],
            };
            tasks::start(&mut self.work, new, at).await.unwrap()
        }

        async fn change(&mut self, task: TaskId, change: Change<'_>, at: OffsetDateTime) {
            tasks::change(&mut self.work, task, 1, change, at)
                .await
                .unwrap();
        }

        async fn done(&mut self, title: &str, at: OffsetDateTime) -> TaskId {
            let task = self.start(title, at).await;
            self.finish(task, 1, at).await;
            task
        }

        async fn finish(&mut self, task: TaskId, round: i32, at: OffsetDateTime) {
            tasks::finish_step(&mut self.work, task, round, 1, "It works.")
                .await
                .unwrap();
            let proof = Proof::Link {
                label: "Report".to_owned(),
                url: "https://example.com/report".to_owned(),
            };
            tasks::prove(&mut self.work, task, round, &proof)
                .await
                .unwrap();
            let done = Change::Finish { by: self.maya };
            tasks::change(&mut self.work, task, round, done, at)
                .await
                .unwrap();
        }

        async fn week(&mut self) -> Week {
            plan::this_week(&mut self.work, self.business, NOW)
                .await
                .unwrap()
        }

        async fn outcomes(&mut self) -> Vec<(bool, String, Option<String>)> {
            let all = plan::outcomes(&mut self.work, self.business).await.unwrap();
            all.into_iter()
                .map(|one| (one.went_well, one.text, one.learned))
                .collect()
        }

        fn miss<'a>(&self, text: &'a str) -> Miss<'a> {
            Miss {
                business: self.business,
                team: self.team,
                text,
                learned: None,
                task: None,
            }
        }
    }

    fn fourteen() -> Reached {
        Reached {
            amount: 14,
            source: "Stripe".to_owned(),
            at: NOW,
        }
    }

    #[tokio::test]
    async fn a_new_goal_takes_the_place_of_the_old_one_which_is_kept() {
        let mut office = office().await;
        assert_eq!(office.goals().await, []);
        office.set(office.goal("Paying customers", 20)).await;
        let team = NewGoal {
            team: Some(office.team),
            ..office.goal("Customers from ads", 6)
        };
        office.set(team).await;
        office.set(office.goal("Talks with buyers", 8)).await;
        let goals = office.goals().await;
        let shown: Vec<_> = goals
            .iter()
            .map(|goal| (goal.team, goal.text.as_str(), goal.target))
            .collect();
        assert_eq!(
            shown,
            [
                (None, "Talks with buyers", 8),
                (Some(office.team), "Customers from ads", 6)
            ]
        );
        let all: Vec<(String, bool)> =
            sqlx::query_as("select text, replaced_at is null from app.goals order by id")
                .fetch_all(office.work.connection())
                .await
                .unwrap();
        assert_eq!(
            all,
            [
                ("Paying customers".to_owned(), false),
                ("Customers from ads".to_owned(), true),
                ("Talks with buyers".to_owned(), true)
            ]
        );
        // Sent once more, because the answer was lost. Nothing stands there twice.
        office.set(office.goal("Talks with buyers", 8)).await;
        assert_eq!(office.goals().await, goals);
    }

    /// R-17: a figure has a source and a time, and it is about the same thing.
    #[tokio::test]
    async fn how_far_a_goal_is_stays_only_while_the_same_is_counted() {
        let mut office = office().await;
        office.set(office.goal("Paying customers", 20)).await;
        let first = office.goals().await.remove(0);
        assert_eq!(first.reached, None);
        let measured = plan::measure(&mut office.work, first.id, &fourteen()).await;
        assert!(measured.unwrap());
        office.set(office.goal("Paying customers", 25)).await;
        let higher = office.goals().await.remove(0);
        assert_eq!((higher.target, higher.reached), (25, Some(fourteen())));
        // The old one is over, so nobody measures it any more.
        let late = plan::measure(&mut office.work, first.id, &fourteen()).await;
        assert!(!late.unwrap());
        office.set(office.goal("Talks with buyers", 25)).await;
        assert_eq!(office.goals().await.remove(0).reached, None);
    }

    #[tokio::test]
    async fn the_database_takes_no_goal_without_words_or_target_and_no_figure_without_source() {
        for (text, target) in [("  ", 20), ("Paying customers", 0)] {
            let mut office = office().await;
            let new = office.goal(text, target);
            assert!(plan::set_goal(&mut office.work, new, NOW).await.is_err());
        }
        let mut office = office().await;
        office.set(office.goal("Paying customers", 20)).await;
        let refused = sqlx::query("update app.goals set reached = 14")
            .execute(office.work.connection())
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("a_figure_has_its_source"));
    }

    #[tokio::test]
    async fn two_windows_that_set_a_goal_at_once_leave_one() {
        let office = office().await;
        let (business, workspace, database) = (office.business, office.workspace, office.database);
        office.work.commit().await.unwrap();
        let set = async |text: &'static str| {
            let mut work = database.store().begin(workspace).await.unwrap();
            let new = NewGoal {
                business,
                team: None,
                text,
                target: 5,
                by: None,
            };
            plan::set_goal(&mut work, new, NOW).await.unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            work.commit().await.unwrap();
        };
        tokio::join!(set("One"), set("Two"), set("Three"));
        let mut work = database.store().begin(workspace).await.unwrap();
        assert_eq!(plan::goals(&mut work, business).await.unwrap().len(), 1);
    }

    /// R-15: nothing is said to have gone well without work that has proof.
    #[tokio::test]
    async fn a_win_needs_a_task_that_is_done() {
        let mut office = office().await;
        let running = office.start("Test a headline", NOW).await;
        let early = plan::went_well(&mut office.work, running, "It worked.", NOW).await;
        assert!(!early.unwrap());
        assert_eq!(office.outcomes().await, []);

        let done = office.done("Pause two ads", NOW).await;
        let kept = plan::went_well(&mut office.work, done, "Ads cost less.", NOW).await;
        assert!(kept.unwrap());
        let [win] = &plan::outcomes(&mut office.work, office.business)
            .await
            .unwrap()[..]
        else {
            unreachable!("one thing went well")
        };
        assert_eq!((win.team, win.task, win.at), (office.team, Some(done), NOW));

        // The owner sent it back, so it is not done, and it did not go well.
        let text = "The wrong two.";
        office.change(done, Change::SendBack { text }, NOW).await;
        assert_eq!(office.outcomes().await, []);
        office.change(done, Change::TakeBack, NOW).await;
        assert_eq!(office.outcomes().await.len(), 1);
    }

    /// What the owner did not accept does not come back with the proof of another try.
    #[tokio::test]
    async fn a_win_belongs_to_the_try_that_it_came_from() {
        let mut office = office().await;
        let task = office.done("Pause two ads", NOW).await;
        plan::went_well(&mut office.work, task, "The first try.", NOW)
            .await
            .unwrap();
        let text = "The wrong two.";
        office.change(task, Change::SendBack { text }, NOW).await;
        office.change(task, Change::GoOn, NOW).await;
        tasks::reopen(&mut office.work, task, 2, 1).await.unwrap();
        office.finish(task, 2, NOW).await;
        assert_eq!(office.outcomes().await, []);
        // Said twice, because the first answer was lost, it stands there once.
        for _ in 0..2 {
            let kept = plan::went_well(&mut office.work, task, "The second try.", NOW).await;
            assert!(kept.unwrap());
        }
        let texts: Vec<_> = office
            .outcomes()
            .await
            .into_iter()
            .map(|one| one.1)
            .collect();
        assert_eq!(texts, ["The second try."]);
    }

    #[tokio::test]
    async fn a_long_win_is_kept_and_one_of_an_agent_that_moved_away_is_not() {
        let mut office = office().await;
        let task = office.done("Pause two ads", NOW).await;
        // Words that do not get shorter when the database packs them.
        let long: Vec<_> = (0..600).map(|_| Uuid::now_v7().to_string()).collect();
        let long = format!("Ads {}", long.join(" "));
        for _ in 0..2 {
            let kept = plan::went_well(&mut office.work, task, &long, NOW).await;
            assert!(kept.unwrap());
        }
        assert_eq!(office.outcomes().await.len(), 1);
        let (_, theirs) = add_business(&mut office.work, "Late payments").await;
        sqlx::query("update app.agents set team_id = $1 where id = $2")
            .bind(Uuid::from(theirs))
            .bind(Uuid::from(office.clara))
            .execute(office.work.connection())
            .await
            .unwrap();
        let kept = plan::went_well(&mut office.work, task, "It worked.", NOW).await;
        assert!(!kept.unwrap());
    }

    #[tokio::test]
    async fn a_team_of_another_business_has_no_goal_and_no_result_here() {
        let mut goals = office().await;
        let (_, theirs) = add_business(&mut goals.work, "Late payments").await;
        let new = NewGoal {
            team: Some(theirs),
            ..goals.goal("Customers from ads", 6)
        };
        let refused = plan::set_goal(&mut goals.work, new, NOW).await.unwrap_err();
        assert!(refused.to_string().contains("belongs to another business"));
        let mut results = office().await;
        let (_, theirs) = add_business(&mut results.work, "Late payments").await;
        let miss = Miss {
            team: theirs,
            ..results.miss("It broke.")
        };
        let refused = plan::went_wrong(&mut results.work, miss, NOW)
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("belongs to another business"));
        // One that all businesses share has results in each.
        let mut shared = office().await;
        let team = add_team(&mut shared.work, None).await;
        let miss = Miss {
            team,
            ..shared.miss("It broke.")
        };
        plan::went_wrong(&mut shared.work, miss, NOW).await.unwrap();
        assert_eq!(shared.outcomes().await.len(), 1);
    }

    /// In summer midnight in Helsinki is at 21:00 UTC, and at 22:00 in winter.
    #[tokio::test]
    async fn the_day_and_the_week_begin_at_midnight_in_summer_too() {
        let mut office = office().await;
        let monday = datetime!(2027-07-11 21:00 UTC);
        let now = datetime!(2027-07-12 09:00 UTC);
        office.done("On Sunday", monday - MOMENT).await;
        let first = office.done("On Monday", monday).await;
        let week = plan::this_week(&mut office.work, office.business, now).await;
        assert_eq!(week.unwrap().done, 1);
        let today = plan::today(&mut office.work, office.business, now).await;
        let today: Vec<_> = today.unwrap().into_iter().map(|one| one.id).collect();
        assert_eq!(today, [first]);
    }

    #[tokio::test]
    async fn the_database_takes_no_win_without_a_task_and_no_lesson_from_one() {
        let mut first = office().await;
        let refused = sqlx::query(
            "insert into app.results (id, business_id, team_id, went_well, text, at)
             select gen_random_uuid(), business_id, id, true, 'It went well', now() from app.teams",
        )
        .execute(first.work.connection())
        .await
        .unwrap_err();
        assert!(refused.to_string().contains("a_win_names_its_task"));
        let mut second = office().await;
        second.done("Pause two ads", NOW).await;
        let refused = sqlx::query(
            "insert into app.results
               (id, business_id, team_id, went_well, text, learned, task_id, round, at)
             select gen_random_uuid(), t.business_id, $1, true, 'Well', 'Do it again', t.id, 1, now()
               from app.tasks t",
        )
        .bind(Uuid::from(second.team))
        .execute(second.work.connection())
        .await
        .unwrap_err();
        assert!(refused.to_string().contains("only_a_miss_teaches"));
    }

    #[tokio::test]
    async fn the_last_three_of_each_are_shown_so_that_both_have_the_same_room() {
        let mut office = office().await;
        for number in 0..5 {
            let at = NOW + Duration::minutes(number);
            let task = office.done("Work", at).await;
            let text = format!("Well {number}");
            plan::went_well(&mut office.work, task, &text, at)
                .await
                .unwrap();
            let text = format!("Wrong {number}");
            let miss = Miss {
                learned: Some("Test first."),
                ..office.miss(&text)
            };
            plan::went_wrong(&mut office.work, miss, at).await.unwrap();
        }
        let all = office.outcomes().await;
        let texts = |went_well| -> Vec<_> {
            all.iter()
                .filter(|one| one.0 == went_well)
                .map(|one| one.1.as_str())
                .collect()
        };
        assert_eq!(texts(true), ["Well 4", "Well 3", "Well 2"]);
        assert_eq!(texts(false), ["Wrong 4", "Wrong 3", "Wrong 2"]);
        assert!(
            all.iter()
                .all(|(well, _, learned)| *well == learned.is_none())
        );
    }

    #[tokio::test]
    async fn the_plan_of_today_has_open_work_and_what_ended_today() {
        let mut office = office().await;
        // The day began at 22:00 UTC, which is midnight in Helsinki.
        let midnight = datetime!(2026-12-24 22:00 UTC);
        office.done("Yesterday", midnight - MOMENT).await;
        let done = office.done("After midnight", midnight).await;
        let failed = office.start("Failed", NOW).await;
        office
            .change(failed, Change::Fail { why: "No access." }, NOW)
            .await;
        let old = office.start("Old", MONDAY - Duration::days(30)).await;
        let waits = office.start("Waits", NOW).await;
        office.change(waits, Change::Wait, NOW).await;
        let today = plan::today(&mut office.work, office.business, NOW).await;
        let today: Vec<_> = today
            .unwrap()
            .into_iter()
            .map(|one| (one.id, one.state, one.agent, one.team))
            .collect();
        let of = |id, state| (id, state, office.clara, office.team);
        assert_eq!(
            today,
            [
                of(waits, State::Waiting),
                of(old, State::Running),
                of(failed, State::Failed),
                of(done, State::Done)
            ]
        );
    }

    #[tokio::test]
    async fn the_week_begins_on_monday_in_helsinki() {
        let mut office = office().await;
        office.done("Last week", MONDAY - MOMENT).await;
        let first = office.done("This week", MONDAY).await;
        let second = office.done("Today", NOW).await;
        let week = |done, sent_back_by_owner| Week {
            done,
            sent_back_by_owner,
        };
        assert_eq!(office.week().await, week(2, 0));
        // It counts also when the work is done again since, and not when the owner took it back.
        let text = "Do it again.";
        office.change(first, Change::SendBack { text }, NOW).await;
        office.change(second, Change::SendBack { text }, NOW).await;
        office.change(second, Change::TakeBack, NOW).await;
        assert_eq!(office.week().await, week(1, 1));
        office.change(first, Change::GoOn, NOW).await;
        assert_eq!(office.week().await, week(1, 1));
        // The checker sends back too, and that is not the owner.
        let third = office.start("Checked", NOW).await;
        let by = office.maya;
        office.change(third, Change::Return { by, text }, NOW).await;
        assert_eq!(office.week().await, week(1, 1));
    }

    #[tokio::test]
    async fn another_business_and_another_workspace_have_their_own() {
        let mut office = office().await;
        office.set(office.goal("Paying customers", 20)).await;
        let task = office.done("Pause two ads", NOW).await;
        plan::went_well(&mut office.work, task, "Ads cost less.", NOW)
            .await
            .unwrap();
        let (other, _) = add_business(&mut office.work, "Late payments").await;
        assert_eq!(plan::goals(&mut office.work, other).await.unwrap(), []);
        assert_eq!(plan::outcomes(&mut office.work, other).await.unwrap(), []);
        assert_eq!(plan::today(&mut office.work, other, NOW).await.unwrap(), []);
        let none = plan::this_week(&mut office.work, other, NOW).await.unwrap();
        assert_eq!((none.done, none.sent_back_by_owner), (0, 0));
        let business = office.business;
        office.work.commit().await.unwrap();
        let two = office.database.store().create_workspace("Two").await;
        let mut work = office.database.store().begin(two.unwrap()).await.unwrap();
        assert_eq!(plan::goals(&mut work, business).await.unwrap(), []);
        assert_eq!(plan::outcomes(&mut work, business).await.unwrap(), []);
    }
}
