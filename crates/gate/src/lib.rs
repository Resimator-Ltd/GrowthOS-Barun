//! The owner gate: the only place an action becomes approved.
//!
//! [`propose`] decides about an action: it may run, or the owner is asked. [`answer`] stores what
//! the owner said, and [`undo`] takes it back. [`start`] is the only way to an [`Approved`] action,
//! and gives each one once. [`expire`] and [`ask_again`] are for when time passes. After [`stop_all`] nothing is approved
//! or started, until [`start_team`].

mod action;
mod after;
mod approved;
pub mod currency;
mod inbox;
mod later;
mod log;
mod propose;
mod provider_limit;
mod question;
mod rules;
mod start;
mod stop;
mod undo;

pub use action::{Action, Prepared};
pub use after::{End, end_of, is_refused, may_begin, open_question, proposed_as};
pub use approved::Approved;
pub use growthos_domain::gate::Scope;
pub use inbox::{
    Answered, Became, Earlier, Shown, Source, State, Step as Progress, count_rules, inbox,
    last_decision, of_business, oldest_question, question, question_about,
};
pub use later::{ask_again, asked_by, expire};
pub use log::{
    Noted, NotedBusiness, note, note_business, note_provider_connected, note_provider_key_replaced,
    note_provider_limit,
};
pub use propose::{Outcome, Proposer, propose};
pub use provider_limit::RaiseProviderLimit;
pub use question::{
    Always, AlwaysFor, Answer, Deadline, Decided, Filter, NewQuestion, NoAnswer, PlanStep, Proof,
    Step, answer,
};
pub use rules::{Ending, Rule, end_rule, rules_given};
pub use start::{Ended, Look, Reversal, finish, give_up_due, look, lost, start, start_reversal};
pub use stop::{Stop, busy, last_stop, refuse_approved, start_team, stop_all};
pub use undo::{Stands, Undone, undo};

/// The kind of job that runs an approved action. It is about the action.
pub const RUN: &str = "run_action";
/// The kind of job that ends a question at its deadline. It is about the question.
pub const DEADLINE: &str = "question_deadline";

/// Why the gate did not do what was asked of it. Nothing ran, and nothing was approved.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The database refused or could not be reached. It also refuses a question with an empty part.
    #[error(transparent)]
    Store(#[from] growthos_store::Error),
    /// The action cannot be written down, or can no longer be read. It does not say why, because
    /// that would repeat a piece of the action, which may be a secret (R-19).
    #[error("the action cannot be written or read")]
    Payload,
    /// The kind of an ordinary action must be the kind that it is stored as.
    #[error("the action names two different kinds")]
    KindDiffers,
    /// One action is about one currency.
    #[error("the action is about two currencies")]
    MixedCurrencies,
    /// The key was used for another action.
    #[error("the key of this action belongs to another one")]
    KeyReused,
    /// The owner must be asked, and there is no question to ask.
    #[error("this needs the owner's yes, and no question came with it")]
    NoQuestion,
    /// What happens with no answer would itself need the owner's yes.
    #[error("what happens with no answer needs a yes of its own")]
    DefaultNeedsYes,
    /// "Always do this" does not exist for this action (R-05).
    #[error("\"Always do this\" cannot be offered for this")]
    NeverARule,
    /// "Always do this" was not offered with this question.
    #[error("\"Always do this\" was not offered")]
    NotOffered,
    /// There is none with this id in this workspace.
    #[error("there is no such question or action")]
    Unknown,
    /// The question was answered.
    #[error("the question was already answered")]
    NotOpen,
    /// The deadline has passed.
    #[error("the question has expired")]
    Expired,
    /// It is no longer what was approved or shown. It needs a new question.
    #[error("this is not what was approved")]
    Changed,
    /// There is no approval that can be used, or it was used already.
    #[error("the action is not approved")]
    NotApproved,
    /// Its time has not come.
    #[error("the action may not run yet")]
    TooEarly,
    /// The yes is too old. It is asked again.
    #[error("the approval is no longer valid")]
    TooLate,
    /// Everything is stopped, or this team is not started again yet (R-09).
    #[error("the agents are stopped")]
    Stopped,
    /// It was undone, but taking it back did not work. It must not be done a second time.
    #[error("what was done before is still there")]
    StillThere,
    /// There is no answer to take back.
    #[error("the question has no answer")]
    NotAnswered,
    /// The 10 minutes are over (R-08).
    #[error("the answer can no longer be undone")]
    UndoOver,
}

impl From<serde_json::Error> for Error {
    fn from(_: serde_json::Error) -> Self {
        Self::Payload
    }
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        Self::Store(error.into())
    }
}
