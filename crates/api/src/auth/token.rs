//! The secret in a sign-in link or a session cookie.

use std::fmt::Write;

use sha2::{Digest, Sha256};

/// 32 random bytes, written as 64 letters and digits. It cannot be printed by accident: it has no
/// `Debug` and no `Display` (R-19).
pub(super) struct Token(String);

impl Token {
    /// A new one, which nobody can guess.
    pub(super) fn new() -> Self {
        let bytes: [u8; 32] = rand::random();
        let mut text = String::with_capacity(64);
        for byte in bytes {
            // Writing to a String cannot fail.
            let _ = write!(text, "{byte:02x}");
        }
        Self(text)
    }

    /// One that came from outside, if it has the right shape.
    pub(super) fn given(text: &str) -> Option<Self> {
        let right =
            text.len() == 64 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        right.then(|| Self(text.to_owned()))
    }

    /// The secret itself, for the mail or the cookie and nothing else.
    pub(super) fn reveal(&self) -> &str {
        &self.0
    }

    /// What the database keeps. It is of no use to someone who reads it there. A plain hash is
    /// enough, because the secret is random and long, not a password.
    pub(super) fn hash(&self) -> Vec<u8> {
        Sha256::digest(&self.0).to_vec()
    }
}
