// With the way back it compiles. This one also makes trybuild build everything, which it needs to
// find the fault in the other one.
use std::sync::Arc;

use growthos_connect::fake::Fake;
use growthos_connect::worker::Services;
use growthos_domain::gate::Act;
use growthos_domain::{Currency, Money};
use growthos_gate::Action;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Note;

impl Action for Note {
    const KIND: &'static str = "note";
    const REVERSIBLE: bool = true;
    fn act(&self) -> Act {
        Act::Ordinary("note".to_owned())
    }
    fn cost(&self) -> Money {
        Money { cents: 0, currency: Currency::EUR }
    }
}

fn main() {
    let _ = Services::default().does_and_reverses::<Note, _>(&Arc::new(Fake::default()));
}
