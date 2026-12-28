// One yes is for one time.
use growthos_gate::Approved;

fn pay(approved: Approved<&'static str>) {
    approved.into_action();
}

fn twice(approved: Approved<&'static str>) {
    pay(approved.clone());
    pay(approved);
}

fn main() {}
