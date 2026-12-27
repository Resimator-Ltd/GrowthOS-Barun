//! Builds the store again when a migration is added or changed. The migrations are read at build
//! time, and cargo does not see that by itself.

fn main() {
    println!("cargo:rerun-if-changed=../../migrations");
}
