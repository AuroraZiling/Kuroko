//! Where the files of a game are.
//!
//! A game's files lie loose in its folder, or together in an [`Archive`] with
//! an index. [`Pack`]s of extra content and patches lie over them, each with a
//! signature of the game's author. [`GameFiles`] finds a file by the path the
//! project knows it by, and gives it an address that the stage on the graphics
//! card, which is made without a game, can [`read`].
//!
//! The web player has none of this: its files are fetched from beside the page.

mod address;
mod archive;
mod key;
mod layers;
mod pack;

pub use crate::{
    address::{read, url},
    archive::{ARCHIVE, Archive},
    key::{Key, KeyError, PublicKey},
    layers::{GameFiles, Layer, Place},
    pack::{BUNDLE, PACK_FILE, PACK_FORMAT, Pack, PackError, PackInfo, Stamp},
};

/// The SHA-256 of `bytes`, in hexadecimal digits.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest as _, Sha256};

    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes.iter().fold(String::new(), |mut text, byte| {
        _ = write!(text, "{byte:02x}");
        text
    })
}

fn damaged(what: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, what.to_string())
}
