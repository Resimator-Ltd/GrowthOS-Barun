//! How a currency is written in an action, such as "EUR".

use growthos_domain::Currency;
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serializer};

/// # Errors
///
/// The writer refuses.
pub fn serialize<S: Serializer>(currency: &Currency, to: S) -> Result<S::Ok, S::Error> {
    to.collect_str(currency)
}

/// # Errors
///
/// It is not three capital letters.
pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Currency, D::Error> {
    let code = String::deserialize(from)?;
    Currency::parse(&code).ok_or_else(|| D::Error::custom("this is no currency"))
}
