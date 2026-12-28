//! A service that does nothing but remember what it was told. For tests only.
#![allow(clippy::unwrap_used, clippy::missing_panics_doc)]

use std::sync::Mutex;

use growthos_gate::{Approved, Reversal};

use crate::{Does, Trouble};

/// Its text is looked for in the released program, which must not hold it.
const MARK: &str = "growthos_fake_service: told to fail";

type Answer = Mutex<Option<Trouble<()>>>;

/// Does one kind of action, and takes it back.
#[derive(Debug)]
pub struct Fake<A> {
    calls: Mutex<Vec<A>>,
    reversed: Mutex<Vec<A>>,
    trouble: Answer,
    undo_trouble: Answer,
}

impl<A> Default for Fake<A> {
    fn default() -> Self {
        Self {
            calls: Mutex::default(),
            reversed: Mutex::default(),
            trouble: Mutex::default(),
            undo_trouble: Mutex::default(),
        }
    }
}

impl<A: Clone> Fake<A> {
    /// Everything it was told to do.
    pub fn calls(&self) -> Vec<A> {
        self.calls.lock().unwrap().clone()
    }

    /// Everything it was told to take back.
    pub fn reversed(&self) -> Vec<A> {
        self.reversed.lock().unwrap().clone()
    }

    /// From now on it is told to do something, and answers with this trouble. Or it works again.
    pub fn answer(&self, trouble: Option<Trouble<()>>) {
        *self.trouble.lock().unwrap() = trouble;
    }

    /// The same for taking something back.
    pub fn answer_undo(&self, trouble: Option<Trouble<()>>) {
        *self.undo_trouble.lock().unwrap() = trouble;
    }
}

fn say(answer: &Answer) -> Result<(), Trouble<&'static str>> {
    match *answer.lock().unwrap() {
        None => Ok(()),
        Some(Trouble::NotDone(())) => Err(Trouble::NotDone(MARK)),
        Some(Trouble::Unsure(())) => Err(Trouble::Unsure(MARK)),
    }
}

impl<A: Send> Does<A> for Fake<A> {
    type Done = ();
    type Failure = &'static str;

    async fn run(&self, approved: Approved<A>) -> Result<(), Trouble<&'static str>> {
        self.calls.lock().unwrap().push(approved.into_action());
        say(&self.trouble)
    }
}

impl<A: Send> Does<Reversal<A>> for Fake<A> {
    type Done = ();
    type Failure = &'static str;

    async fn run(&self, approved: Approved<Reversal<A>>) -> Result<(), Trouble<&'static str>> {
        let Reversal(action) = approved.into_action();
        self.reversed.lock().unwrap().push(action);
        say(&self.undo_trouble)
    }
}
