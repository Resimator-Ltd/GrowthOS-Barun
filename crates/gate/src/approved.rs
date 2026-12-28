/// An action that may run now, once. Whatever acts on the world takes one, by value, so that code
/// that tries to act without the gate does not compile (R-04, D3).
///
/// Only this crate can make one, and it cannot be copied. The gate does not make any yet: that
/// comes with the questions and answers in the database.
#[derive(Debug)]
#[must_use = "an approved action that nobody runs is lost"]
pub struct Approved<A> {
    action: A,
}

impl<A> Approved<A> {
    /// What was approved, for the one that runs it. The approval is used up.
    pub fn into_action(self) -> A {
        self.action
    }

    /// Makes an approval that no owner gave. For the tests of a connector.
    #[cfg(feature = "testing")]
    pub fn without_the_owner(action: A) -> Self {
        Self { action }
    }
}
