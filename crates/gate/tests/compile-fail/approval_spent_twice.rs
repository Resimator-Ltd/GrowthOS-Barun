// Running the action uses the approval up.
use growthos_gate::Approved;

fn twice(approved: Approved<&'static str>) {
    approved.into_action();
    approved.into_action();
}

fn main() {}
