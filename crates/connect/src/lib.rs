//! The secret vault, connections and one adapter per outside service.

#[cfg(feature = "testing")]
pub mod fake;
pub mod worker;

use growthos_gate::Approved;

/// An outside service that can do one kind of action. Every function of an adapter that changes
/// something out there is this one, so that none can be called without an approval (R-04).
pub trait Does<A> {
    /// What the service answers when it is done.
    type Done;
    /// Why it was not done.
    type Failure;

    /// Does it, once.
    fn run(
        &self,
        approved: Approved<A>,
    ) -> impl Future<Output = Result<Self::Done, Self::Failure>> + Send;
}
