//! Prints the document that describes the api, for `just contract`.

fn main() -> Result<(), serde_json::Error> {
    println!(
        "{}",
        serde_json::to_string_pretty(&growthos_api::document())?
    );
    Ok(())
}
