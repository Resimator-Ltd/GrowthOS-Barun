// A key cannot be printed, logged, copied or sent to the browser (R-19).
use growthos_connect::vault::Secret;

fn is_serialized(_: impl serde::Serialize) {}

fn main() {
    let key = Secret::new(String::new());
    println!("{key}");
    println!("{key:?}");
    let _ = key.clone();
    is_serialized(key);
}
