//! The secret vault, connections and one adapter per outside service.
#![warn(clippy::print_stdout, clippy::print_stderr)]

#[cfg(feature = "testing")]
pub mod fake;
pub mod fetch;
pub mod models;
pub mod providers;
pub mod vault;
pub mod worker;

use growthos_gate::Approved;

/// An outside service that can do one kind of action. Every function of an adapter that changes
/// something out there is this one, so that none can be called without an approval (R-04).
pub trait Does<A> {
    /// What the service answers when it is done.
    type Done;
    /// What went wrong.
    type Failure;

    /// Does it, once.
    fn run(
        &self,
        approved: Approved<A>,
    ) -> impl Future<Output = Result<Self::Done, Trouble<Self::Failure>>> + Send;
}

/// How an action went wrong. Only [`Trouble::NotDone`] may be tried again after a new yes, so a
/// service that is not certain says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble<F> {
    /// It is certain that nothing was done, for example because the service said no.
    NotDone(F),
    /// It may have been done: the service did not answer in time, or not clearly.
    Unsure(F),
}
