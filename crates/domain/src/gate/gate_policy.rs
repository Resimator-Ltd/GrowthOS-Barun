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
        Act::Money(MoneyAct::RaiseBudget),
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
            Act::Money(MoneyAct::MoveInside { .. } | MoneyAct::RaiseBudget | MoneyAct::Pay)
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
fn in_use(scope: Scope, moved: i64) -> RuleInUse {
    RuleInUse {
        id: id(RULE),
        rule: StandingRule::new(scope, &moves(15_000), Some(eur(15_000))).expect("a rule"),
        moved_this_month: Some(eur(moved)),
    }
}

fn ordinary_rule(scope: Scope) -> RuleInUse {
    RuleInUse {
        id: id(RULE),
        rule: StandingRule::new(scope, &ordinary(), None).expect("a rule"),
        moved_this_month: None,
    }
}

fn decide_with(permission: Permission, rules: &[RuleInUse], proposal: &Proposal) -> Decision {
    decide(
        &Policy {
            permission,
            stopped: false,
            rules,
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
                    decide_with(
                        permission,
                        &[in_use(scope.clone(), moved)],
                        &proposal(moves(amount))
                    ),
                    expected,
                    "{permission:?} {scope:?} moved {moved}, wants {amount}"
                );
            }
        }
    }
}

#[test]
fn r05_a_rule_does_not_cover_an_amount_that_makes_no_sense() {
    let ask = |rule: RuleInUse, amount: Money| {
        let act = Act::Money(MoneyAct::MoveInside {
            budget: id(ADS),
            amount,
        });
        assert_eq!(
            decide_with(Permission::Act, std::slice::from_ref(&rule), &proposal(act)),
            Decision::Ask,
            "{amount:?} after {:?}",
            rule.moved_this_month
        );
    };
    let usd = Money {
        cents: 1,
        currency: Currency::parse("USD").expect("a currency"),
    };
    let scope = || Scope::Agent(id(AGENT));
    // A move backwards would make room for more than was shown.
    ask(in_use(scope(), 0), eur(0));
    ask(in_use(scope(), 100), eur(-1));
    ask(in_use(scope(), 0), usd);
    ask(in_use(scope(), i64::MAX), eur(1));
    ask(in_use(scope(), -1), eur(1));
    ask(
        RuleInUse {
            moved_this_month: None,
            ..in_use(scope(), 0)
        },
        eur(1),
    );
    ask(
        RuleInUse {
            moved_this_month: Some(usd),
            ..in_use(scope(), 0)
        },
        eur(1),
    );
    // Both in another currency than the rule.
    ask(
        RuleInUse {
            moved_this_month: Some(usd),
            ..in_use(scope(), 0)
        },
        usd,
    );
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
            decide_with(Permission::Act, &[in_use(scope.clone(), 0)], &wrong),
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

/// Every mix of the edges: without a rule that covers exactly this move, none of the acts that
/// always wait runs.
#[test]
fn r01_no_mix_of_settings_lets_an_act_run_that_waits() {
    let edges = [i64::MIN, -1, 0, 1, 14_999, 15_000, 15_001, i64::MAX];
    let mut rules: Vec<RuleInUse> = scopes().into_iter().map(ordinary_rule).collect();
    for scope in scopes() {
        rules.extend(edges.map(|moved| in_use(scope.clone(), moved)));
    }
    let mut acts = always_wait();
    acts.extend(edges.map(moves));

    let (mut ran, mut asked) = (0, 0);
    for permission in Permission::ALL {
        for rule in &rules {
            for act in &acts {
                let decision = decide_with(
                    permission,
                    std::slice::from_ref(rule),
                    &proposal(act.clone()),
                );
                let covered = match (act, rule.moved_this_month) {
                    (Act::Money(MoneyAct::MoveInside { amount, .. }), Some(moved)) => {
                        let total = i128::from(moved.cents) + i128::from(amount.cents);
                        moved.cents >= 0 && amount.cents > 0 && total <= 15_000
                    }
                    _ => false,
                };
                if covered {
                    ran += 1;
                    assert_eq!(decision, BY_RULE(), "{permission:?} {rule:?} {act:?}");
                } else {
                    asked += 1;
                    assert_eq!(decision, Decision::Ask, "{permission:?} {rule:?} {act:?}");
                }
            }
        }
    }
    assert!(ran > 0 && asked > 1_000, "{ran} ran, {asked} asked");
}

#[test]
fn r09_after_the_stop_everything_is_refused() {
    let rules = [
        in_use(Scope::Agent(id(AGENT)), 0),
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
            };
            assert_eq!(
                decide(&policy, &proposal(act.clone())),
                Decision::Refuse(Refusal::Stopped),
                "{permission:?} {act:?}"
            );
        }
    }
}
