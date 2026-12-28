use uuid::Uuid;

use super::*;
use crate::Currency;

const AGENT: u128 = 1;
const OTHER: u128 = 2;
const BUSINESS: u128 = 3;
const ADS: u128 = 4;
const RULE: u128 = 5;

const fn eur(cents: i64) -> Money {
    Money {
        cents,
        currency: Currency::EUR,
    }
}

fn id<T: From<Uuid>>(number: u128) -> T {
    Uuid::from_u128(number).into()
}

fn proposal(act: Act) -> Proposal {
    Proposal {
        agent: id(AGENT),
        role: "Marketing".to_owned(),
        business: Some(id(BUSINESS)),
        act,
        cost: eur(0),
    }
}

fn moves(cents: i64) -> Act {
    Act::Money(MoneyAct::MoveInside {
        budget: id(ADS),
        amount: eur(cents),
    })
}

fn ordinary() -> Act {
    Act::Ordinary("calendar.add".to_owned())
}

/// One of each act that always waits. The match stops the build when an act is added, so that
/// somebody decides where it belongs.
fn always_wait() -> Vec<Act> {
    let all = vec![
        moves(1),
        Act::Money(MoneyAct::RaiseBudget { budget: id(ADS) }),
        Act::Money(MoneyAct::Pay),
        Act::Publish,
        Act::Message,
        Act::LiveTrade,
        Act::SignUpOrPay,
        Act::AcceptTerms,
        Act::SecretChange,
        Act::Destructive,
    ];
    for act in &all {
        match act {
            Act::Money(
                MoneyAct::MoveInside { .. } | MoneyAct::RaiseBudget { .. } | MoneyAct::Pay,
            )
            | Act::Publish
            | Act::Message
            | Act::LiveTrade
            | Act::SignUpOrPay
            | Act::AcceptTerms
            | Act::SecretChange
            | Act::Destructive => {}
            Act::Ordinary(_) => panic!("an ordinary act does not always wait"),
        }
    }
    all
}

fn scopes() -> [Scope; 3] {
    [
        Scope::Agent(id(AGENT)),
        Scope::Business(id(BUSINESS)),
        Scope::Role("Marketing".to_owned()),
    ]
}

/// The rule of the frame `R1-Question`: up to €150 a month between ad channels.
fn money_rule(scope: Scope) -> RuleInUse {
    RuleInUse {
        id: id(RULE),
        rule: StandingRule::new(scope, &moves(15_000), Some(eur(15_000))).expect("a rule"),
    }
}

fn ordinary_rule(scope: Scope) -> RuleInUse {
    RuleInUse {
        id: id(RULE),
        rule: StandingRule::new(scope, &ordinary(), None).expect("a rule"),
    }
}

fn decide_with(permission: Permission, rules: &[RuleInUse], proposal: &Proposal) -> Decision {
    decide_after(permission, rules, Some(eur(0)), proposal)
}

fn decide_after(
    permission: Permission,
    rules: &[RuleInUse],
    moved_this_month: Option<Money>,
    proposal: &Proposal,
) -> Decision {
    decide(
        &Policy {
            permission,
            stopped: false,
            rules,
            moved_this_month: moved_this_month.map(|amount| MovedThisMonth {
                budget: id(ADS),
                amount,
            }),
        },
        proposal,
    )
}

const BY_RULE: fn() -> Decision = || Decision::Run {
    rule: Some(id(RULE)),
};

#[test]
fn r01_money_publishing_messages_and_trades_wait_at_every_level() {
    for permission in Permission::ALL {
        for act in always_wait() {
            assert_eq!(
                decide_with(permission, &[], &proposal(act.clone())),
                Decision::Ask,
                "{permission:?} {act:?}"
            );
        }
    }
}

#[test]
fn r02_an_ordinary_act_goes_as_far_as_the_permission() {
    let alone = Decision::Run { rule: None };
    for (permission, expected) in [
        (Permission::Suggest, Decision::Ask),
        (Permission::Ask, Decision::Ask),
        (Permission::ActAndReport, alone),
        (Permission::Act, alone),
    ] {
        assert_eq!(
            decide_with(permission, &[], &proposal(ordinary())),
            expected,
            "{permission:?}"
        );
    }
}

#[test]
fn r02_a_permission_is_a_word() {
    assert_eq!(
        Permission::ALL.map(Permission::word),
        ["Suggest", "Ask", "Act and report", "Act"]
    );
}

#[test]
fn r05_only_a_move_inside_a_budget_can_become_a_rule() {
    for act in always_wait() {
        for amount in [None, Some(eur(15_000))] {
            let rule = StandingRule::new(Scope::Agent(id(AGENT)), &act, amount);
            let may = matches!(act, Act::Money(MoneyAct::MoveInside { .. })) && amount.is_some();
            assert_eq!(rule.is_ok(), may, "{act:?} {amount:?}");
        }
    }
}

#[test]
fn r05_the_amount_of_a_rule_must_make_sense() {
    let scope = || Scope::Agent(id(AGENT));
    let usd = Money {
        cents: 15_000,
        currency: Currency::parse("USD").expect("a currency"),
    };
    for amount in [eur(0), eur(-1), usd] {
        assert_eq!(
            StandingRule::new(scope(), &moves(1), Some(amount)),
            Err(NeverARule),
            "{amount:?}"
        );
    }
    // An amount beside an act without money was never shown for that act.
    assert_eq!(
        StandingRule::new(scope(), &ordinary(), Some(eur(1))),
        Err(NeverARule)
    );
}

#[test]
fn r05_a_rule_covers_a_move_up_to_the_amount_and_not_one_cent_more() {
    for permission in Permission::ALL {
        for scope in scopes() {
            for (moved, amount, expected) in [
                (0, 15_000, BY_RULE()),
                (0, 15_001, Decision::Ask),
                (14_999, 1, BY_RULE()),
                (14_999, 2, Decision::Ask),
                (15_000, 1, Decision::Ask),
                (20_000, 1, Decision::Ask),
            ] {
                assert_eq!(
                    decide_after(
                        permission,
                        &[money_rule(scope.clone())],
                        Some(eur(moved)),
                        &proposal(moves(amount))
                    ),
                    expected,
                    "{permission:?} {scope:?} moved {moved}, wants {amount}"
                );
            }
        }
    }
}

/// The owner may say it twice, or to an agent and to its role. The amount shown stays the amount
/// for the month.
#[test]
fn r05_two_rules_for_one_budget_do_not_add_up() {
    let [agent, _, role] = scopes();
    for rules in [
        [money_rule(agent.clone()), money_rule(agent.clone())],
        [money_rule(agent), money_rule(role)],
    ] {
        for (moved, amount, expected) in [
            (0, 15_000, BY_RULE()),
            (0, 15_001, Decision::Ask),
            (15_000, 1, Decision::Ask),
            (15_000, 15_000, Decision::Ask),
        ] {
            assert_eq!(
                decide_after(
                    Permission::Act,
                    &rules,
                    Some(eur(moved)),
                    &proposal(moves(amount))
                ),
                expected,
                "moved {moved}, wants {amount}"
            );
        }
    }
}

#[test]
fn r05_a_rule_does_not_cover_an_amount_that_makes_no_sense() {
    let usd = Money {
        cents: 1,
        currency: Currency::parse("USD").expect("a currency"),
    };
    for (moved, amount) in [
        (Some(eur(0)), eur(0)),
        // A move backwards would make room for more than was shown.
        (Some(eur(100)), eur(-1)),
        (Some(eur(-1)), eur(1)),
        (Some(eur(i64::MAX)), eur(1)),
        (Some(eur(0)), usd),
        (Some(usd), eur(1)),
        // Both in another currency than the rule.
        (Some(usd), usd),
        // Nobody knows what was moved.
        (None, eur(1)),
    ] {
        let act = Act::Money(MoneyAct::MoveInside {
            budget: id(ADS),
            amount,
        });
        let rules = [money_rule(Scope::Agent(id(AGENT)))];
        assert_eq!(
            decide_after(Permission::Act, &rules, moved, &proposal(act)),
            Decision::Ask,
            "{amount:?} after {moved:?}"
        );
    }
}

/// The amount that was moved in another budget says nothing about this one.
#[test]
fn r05_what_was_moved_in_another_budget_does_not_count_as_known() {
    let rules = [money_rule(Scope::Agent(id(AGENT)))];
    for (budget, expected) in [(ADS, BY_RULE()), (OTHER, Decision::Ask)] {
        let policy = Policy {
            permission: Permission::Act,
            stopped: false,
            rules: &rules,
            moved_this_month: Some(MovedThisMonth {
                budget: id(budget),
                amount: eur(0),
            }),
        };
        assert_eq!(decide(&policy, &proposal(moves(1))), expected);
    }
}

/// Whatever it is called, and whatever rule there is.
#[test]
fn r01_what_costs_money_waits_at_every_level() {
    for scope in scopes() {
        let rules = [ordinary_rule(scope.clone()), money_rule(scope)];
        for permission in Permission::ALL {
            for act in [ordinary(), moves(1)] {
                for (cost, expected) in [(0, true), (1, false), (-1, false)] {
                    let proposal = Proposal {
                        cost: eur(cost),
                        ..proposal(act.clone())
                    };
                    let decision = decide_with(permission, &rules, &proposal);
                    assert_eq!(decision != Decision::Ask, expected, "{act:?} for {cost}");
                    let decision = decide_with(permission, &[], &proposal);
                    assert!(cost == 0 || decision == Decision::Ask, "{act:?} for {cost}");
                }
            }
        }
    }
}

#[test]
fn r05_a_rule_counts_only_for_whom_and_what_it_was_given() {
    let other_agent = Proposal {
        agent: id(OTHER),
        ..proposal(moves(1))
    };
    let other_business = Proposal {
        business: Some(id(OTHER)),
        ..proposal(moves(1))
    };
    let shared = Proposal {
        business: None,
        ..proposal(moves(1))
    };
    let other_role = Proposal {
        role: "Sales".to_owned(),
        ..proposal(moves(1))
    };
    let other_budget = proposal(Act::Money(MoneyAct::MoveInside {
        budget: id(OTHER),
        amount: eur(1),
    }));
    let [agent, business, role] = scopes();
    for (scope, wrong) in [
        (agent.clone(), other_agent),
        (business.clone(), other_business),
        (business, shared),
        (role, other_role),
        (agent.clone(), other_budget),
    ] {
        assert_eq!(
            decide_with(Permission::Act, &[money_rule(scope.clone())], &wrong),
            Decision::Ask,
            "{scope:?} {wrong:?}"
        );
    }
    let other_kind = proposal(Act::Ordinary("calendar.remove".to_owned()));
    assert_eq!(
        decide_with(Permission::Ask, &[ordinary_rule(agent)], &other_kind),
        Decision::Ask
    );
}

#[test]
fn r05_a_rule_lets_an_ordinary_repeat_run() {
    for permission in [Permission::Suggest, Permission::Ask] {
        for scope in scopes() {
            assert_eq!(
                decide_with(permission, &[ordinary_rule(scope)], &proposal(ordinary())),
                BY_RULE(),
                "{permission:?}"
            );
        }
    }
}

/// Every mix of the edges, with every set of rules: without a rule that covers exactly this move,
/// none of the acts that always wait runs.
#[test]
fn r01_no_mix_of_settings_lets_an_act_run_that_waits() {
    let edges = [i64::MIN, -1, 0, 1, 14_999, 15_000, 15_001, i64::MAX];
    let all: Vec<RuleInUse> = scopes()
        .into_iter()
        .flat_map(|scope| [ordinary_rule(scope.clone()), money_rule(scope)])
        .collect();
    let mut acts = always_wait();
    acts.extend(edges.map(moves));

    let (mut ran, mut asked) = (0, 0);
    for set in 0..1_usize << all.len() {
        let rules: Vec<RuleInUse> = (0..all.len())
            .filter(|place| set >> place & 1 == 1)
            .map(|place| all[place].clone())
            .collect();
        let any_for_money = (0..all.len()).any(|place| place % 2 == 1 && set >> place & 1 == 1);
        for permission in Permission::ALL {
            for moved in edges.map(Some).into_iter().chain([None]) {
                for act in &acts {
                    let covered = match (act, moved) {
                        (Act::Money(MoneyAct::MoveInside { amount, .. }), Some(moved)) => {
                            let total = i128::from(moved) + i128::from(amount.cents);
                            any_for_money && moved >= 0 && amount.cents > 0 && total <= 15_000
                        }
                        _ => false,
                    };
                    let expected = if covered { BY_RULE() } else { Decision::Ask };
                    *(if covered { &mut ran } else { &mut asked }) += 1;
                    assert_eq!(
                        decide_after(permission, &rules, moved.map(eur), &proposal(act.clone())),
                        expected,
                        "{permission:?} {rules:?} {moved:?} {act:?}"
                    );
                }
            }
        }
    }
    assert!(ran > 1_000 && asked > 10_000, "{ran} ran, {asked} asked");
}

#[test]
fn r09_after_the_stop_everything_is_refused() {
    let rules = [
        money_rule(Scope::Agent(id(AGENT))),
        ordinary_rule(Scope::Agent(id(AGENT))),
    ];
    let mut acts = always_wait();
    acts.push(ordinary());
    for permission in Permission::ALL {
        for act in &acts {
            let policy = Policy {
                permission,
                stopped: true,
                rules: &rules,
                moved_this_month: None,
            };
            assert_eq!(
                decide(&policy, &proposal(act.clone())),
                Decision::Refuse(Refusal::Stopped),
                "{permission:?} {act:?}"
            );
        }
    }
}
