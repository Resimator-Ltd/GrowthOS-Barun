// Only the gate can say that the owner approved something.
use growthos_gate::Approved;

fn main() {
    let _ = Approved {
        action: "pay €500",
    };
}
