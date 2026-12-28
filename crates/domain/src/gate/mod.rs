//! The policy of the owner gate, as a pure function: may this run, must the owner be asked, or is
//! it refused.

use crate::{AgentId, BudgetId, BusinessId, Money, RuleId};

#[cfg(test)]
mod gate_policy;

/// How far an agent may go alone (R-02). None of them reaches the classes that always wait (R-01).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Permission {
    /// It can only propose.
    Suggest,
    /// It prepares the work and waits for a yes.
    Ask,
    /// It does the work and tells the owner.
    ActAndReport,
    /// It does the work and logs it.
    Act,
}

impl Permission {
    pub const ALL: [Self; 4] = [Self::Suggest, Self::Ask, Self::ActAndReport, Self::Act];

    /// The word that the owner reads. Never a number (R-02).
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Suggest => "Suggest",
            Self::Ask => "Ask",
            Self::ActAndReport => "Act and report",
            Self::Act => "Act",
        }
    }
}

/// What an agent wants to do in the world. Every value but [`Act::Ordinary`] waits for the owner.
///
/// The code that builds the action names what it is, never a model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Money(MoneyAct),
    /// Puts something where others can see it.
    Publish,
    /// Writes to a real person.
    Message,
    /// A trade with real money.
    LiveTrade,
    /// A yes only opens the service's own page. The owner signs up and pays there (R-03).
    SignUpOrPay,
    /// The owner accepts them on the other party's page (R-03).
    AcceptTerms,
    /// Changes a key, a token or a password.
    SecretChange,
    /// Cannot be taken back, such as deleting.
    Destructive,
    /// None of the above. The name says which kind, such as `calendar.add`.
    Ordinary(String),
}

/// What happens to the money.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoneyAct {
    /// From one place to another inside one budget that the owner approved. The budget stays as
    /// large as it was, and nobody new is paid. The code that moves it checks that both places
    /// belong to this budget.
    MoveInside { budget: BudgetId, amount: Money },
    /// Makes a budget larger.
    RaiseBudget { budget: BudgetId },
    /// Pays someone.
    Pay,
}

/// An action, before anybody said yes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proposal {
    pub agent: AgentId,
    /// The role of the agent, such as Marketing.
    pub role: String,
    /// None for an agent that all businesses share.
    pub business: Option<BusinessId>,
    pub act: Act,
    /// What running it costs. Zero when it is free, so that nobody can leave it out.
    pub cost: Money,
}

/// For whom an "Always do this" counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Agent(AgentId),
    Business(BusinessId),
    Role(String),
}

/// An "Always do this" of the owner (R-05). It can be made only for what it may cover.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StandingRule {
    scope: Scope,
    covers: Covers,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Covers {
    MovesInside {
        budget: BudgetId,
        up_to_a_month: Money,
    },
    Ordinary(String),
}

/// "Always do this" does not exist for this act (R-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeverARule;

/// A rule that the owner has not taken back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleInUse {
    pub id: RuleId,
    pub rule: StandingRule,
}

/// What rules let through this month in one budget, for every agent, by rules taken back as well,
/// and also what is still to run. It is one amount for all rules together, because the owner was
/// promised a limit for the month and not for each rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovedThisMonth {
    pub budget: BudgetId,
    pub amount: Money,
}

/// What the owner has set, for the agent that proposes.
#[derive(Clone, Copy, Debug)]
pub struct Policy<'a> {
    pub permission: Permission,
    /// The emergency stop, or the agent's team has not started again after it (R-09).
    pub stopped: bool,
    pub rules: &'a [RuleInUse],
    /// For a move inside a budget. Nothing when it is not known, and then the owner is asked.
    pub moved_this_month: Option<MovedThisMonth>,
}

/// What the gate does with a proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    /// It may run. With a rule when only that "Always do this" allows it, for the log.
    Run { rule: Option<RuleId> },
    /// It waits for the owner's yes.
    Ask,
    /// It does not run, and the owner is not asked.
    Refuse(Refusal),
}

/// Why the gate refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Stopped,
}

impl StandingRule {
    /// Makes a rule from the act that the owner said "Always do this" to. A move of money needs the
    /// amount for the whole month that the owner was shown, and nothing else takes one.
    ///
    /// # Errors
    ///
    /// The act always waits for the owner, or the amount makes no sense.
    pub fn new(scope: Scope, act: &Act, up_to_a_month: Option<Money>) -> Result<Self, NeverARule> {
        let covers = match (act, up_to_a_month) {
            (Act::Money(MoneyAct::MoveInside { budget, amount }), Some(up_to_a_month))
                if up_to_a_month.cents > 0 && up_to_a_month.currency == amount.currency =>
            {
                Covers::MovesInside {
                    budget: *budget,
                    up_to_a_month,
                }
            }
            (Act::Ordinary(kind), None) => Covers::Ordinary(kind.clone()),
            (
                Act::Money(
                    MoneyAct::MoveInside { .. } | MoneyAct::RaiseBudget { .. } | MoneyAct::Pay,
                )
                | Act::Publish
                | Act::Message
                | Act::LiveTrade
                | Act::SignUpOrPay
                | Act::AcceptTerms
                | Act::SecretChange
                | Act::Destructive
                | Act::Ordinary(_),
                _,
            ) => return Err(NeverARule),
        };
        Ok(Self { scope, covers })
    }
}

impl Scope {
    fn includes(&self, proposal: &Proposal) -> bool {
        match self {
            Self::Agent(agent) => *agent == proposal.agent,
            Self::Business(business) => Some(*business) == proposal.business,
            Self::Role(role) => *role == proposal.role,
        }
    }
}

impl RuleInUse {
    /// Whether the owner's "Always do this" is a yes to this proposal too.
    fn covers(&self, proposal: &Proposal, moved_this_month: Option<MovedThisMonth>) -> bool {
        self.rule.scope.includes(proposal)
            && proposal.cost.cents == 0
            && match (&self.rule.covers, &proposal.act) {
                (
                    Covers::MovesInside {
                        budget,
                        up_to_a_month,
                    },
                    Act::Money(MoneyAct::MoveInside {
                        budget: from,
                        amount,
                    }),
                ) => {
                    budget == from
                        && amount.cents > 0
                        && moved_this_month
                            .filter(|moved| moved.budget == *from && moved.amount.cents >= 0)
                            .and_then(|moved| moved.amount.plus(*amount))
                            .is_some_and(|total| {
                                total.currency == up_to_a_month.currency
                                    && total.cents <= up_to_a_month.cents
                            })
                }
                (Covers::Ordinary(kind), Act::Ordinary(this)) => kind == this,
                (Covers::MovesInside { .. } | Covers::Ordinary(_), _) => false,
            }
    }
}

/// Decides about one proposal. It does nothing else.
#[must_use]
pub fn decide(policy: &Policy<'_>, proposal: &Proposal) -> Decision {
    if policy.stopped {
        return Decision::Refuse(Refusal::Stopped);
    }
    if let Some(rule) = policy
        .rules
        .iter()
        .find(|rule| rule.covers(proposal, policy.moved_this_month))
    {
        return Decision::Run {
            rule: Some(rule.id),
        };
    }
    match (&proposal.act, policy.permission) {
        (Act::Ordinary(_), Permission::ActAndReport | Permission::Act)
            if proposal.cost.cents == 0 =>
        {
            Decision::Run { rule: None }
        }
        // What costs money waits, whatever it is called (R-01).
        (
            Act::Ordinary(_)
            | Act::Money(MoneyAct::MoveInside { .. } | MoneyAct::RaiseBudget { .. } | MoneyAct::Pay)
            | Act::Publish
            | Act::Message
            | Act::LiveTrade
            | Act::SignUpOrPay
            | Act::AcceptTerms
            | Act::SecretChange
            | Act::Destructive,
            Permission::Suggest | Permission::Ask | Permission::ActAndReport | Permission::Act,
        ) => Decision::Ask,
    }
}
