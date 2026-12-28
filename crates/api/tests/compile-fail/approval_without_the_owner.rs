// The way to make an approval for a test is not there for a program that did not ask for it.
use growthos_gate::Approved;

fn main() {
    let _ = Approved::without_the_owner("pay");
}
