//! Keys that sign and check, written as `nsh keygen` writes them, so that one
//! pair serves a game's updates and its packs.

use std::fmt;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use thiserror::Error;

/// Why something is no key.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum KeyError {
    /// It is not 32 bytes in base64, or no point of the curve.
    #[error("this is no key")]
    NotAKey,
    /// The system gave no random numbers.
    #[error("the system gives no random numbers: {0}")]
    Random(String),
}

/// A secret key.
#[derive(Clone)]
pub struct Key(SigningKey);

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key({})", self.public())
    }
}

/// The key that goes with a [`Key`], for everybody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKey(VerifyingKey);

fn bytes(text: &str) -> Result<[u8; 32], KeyError> {
    let bytes = STANDARD.decode(text.trim()).ok();
    bytes
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(KeyError::NotAKey)
}

impl Key {
    /// A new one.
    pub fn generate() -> Result<Self, KeyError> {
        let mut seed = [0; 32];
        getrandom::fill(&mut seed).map_err(|error| KeyError::Random(error.to_string()))?;
        Ok(Self(SigningKey::from_bytes(&seed)))
    }

    /// Reads one.
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        Ok(Self(SigningKey::from_bytes(&bytes(text)?)))
    }

    /// The text [`parse`](Self::parse) reads.
    pub fn to_text(&self) -> String {
        STANDARD.encode(self.0.to_bytes())
    }

    /// Its public key.
    pub fn public(&self) -> PublicKey {
        PublicKey(self.0.verifying_key())
    }

    /// Signs `message`, which is said to be a `what`: a signature of one kind
    /// of thing is none of another.
    pub fn sign(&self, what: &str, message: &[u8]) -> String {
        STANDARD.encode(self.0.sign(&framed(what, message)).to_bytes())
    }
}

impl PublicKey {
    /// Reads one.
    pub fn parse(text: &str) -> Result<Self, KeyError> {
        let key = VerifyingKey::from_bytes(&bytes(text)?);
        key.map(Self).map_err(|_| KeyError::NotAKey)
    }

    /// Whether `signature` is one of this key for the `message`, which is
    /// said to be a `what`.
    pub fn verifies(&self, what: &str, message: &[u8], signature: &str) -> bool {
        let signature = STANDARD.decode(signature.trim()).ok();
        let signature = signature.and_then(|bytes| Signature::from_slice(&bytes).ok());
        signature.is_some_and(|signature| {
            let message = framed(what, message);
            self.0.verify_strict(&message, &signature).is_ok()
        })
    }
}

impl fmt::Display for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&STANDARD.encode(self.0.to_bytes()))
    }
}

fn framed(what: &str, message: &[u8]) -> Vec<u8> {
    [what.as_bytes(), b"\0", message].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_signature_is_of_one_key_for_one_message() {
        let (key, other) = (Key::generate().expect("a"), Key::generate().expect("b"));
        let signature = key.sign("pack", b"hello");
        let public = PublicKey::parse(&key.public().to_string()).expect("a key");
        assert!(public.verifies("pack", b"hello", &signature));
        assert!(!public.verifies("pack", b"hallo", &signature));
        assert!(!public.verifies("release", b"hello", &signature));
        assert!(!other.public().verifies("pack", b"hello", &signature));
        assert!(!public.verifies("pack", b"hello", "nonsense"));
        let again = Key::parse(&format!("{}\n", key.to_text())).expect("a key");
        assert_eq!(again.sign("pack", b"hello"), signature);
        assert_eq!(Key::parse("AgAA").err(), Some(KeyError::NotAKey));
        assert!(!format!("{key:?}").contains(&key.to_text()));
    }
}
