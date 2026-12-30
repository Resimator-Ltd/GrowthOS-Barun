// Whoever stores a key cannot read it again. Only the adapters in `connect` can (R-19).
use growthos_connect::vault::Secret;

fn main() {
    let key = Secret::new(String::new());
    let _ = key.read();
    let _ = key.0;
}
