//! A service that does nothing but remember what it was told. For tests only.
#![allow(clippy::unwrap_used, clippy::missing_panics_doc)]

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use growthos_gate::Approved;

use crate::Does;

/// Its text is looked for in the released program, which must not hold it.
const MARK: &str = "growthos_fake_service: told to fail";

/// Takes one kind of action, or taking one back.
#[derive(Debug)]
pub struct Fake<A> {
    calls: Mutex<Vec<A>>,
    fails: AtomicBool,
}

impl<A> Default for Fake<A> {
    fn default() -> Self {
        Self {
            calls: Mutex::new(Vec::new()),
            fails: AtomicBool::new(false),
        }
    }
}

impl<A: Clone> Fake<A> {
    /// Everything it was told to do.
    pub fn calls(&self) -> Vec<A> {
        self.calls.lock().unwrap().clone()
    }

    /// From now on it is told, and answers that it did not work. Or that it does again.
    pub fn fail(&self, fails: bool) {
        self.fails.store(fails, Ordering::SeqCst);
    }
}

impl<A: Send> Does<A> for Fake<A> {
    type Done = ();
    type Failure = &'static str;

    async fn run(&self, approved: Approved<A>) -> Result<(), &'static str> {
        self.calls.lock().unwrap().push(approved.into_action());
        if self.fails.load(Ordering::SeqCst) {
            return Err(MARK);
        }
        Ok(())
    }
}
