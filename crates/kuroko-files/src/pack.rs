//! Packs: folders with changes to a game, signed by its author.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{ARCHIVE, Archive, Key, PublicKey, archive::stamp, sha256};

/// What says that a folder is a pack.
pub const PACK_FILE: &str = "pack.json";
/// The version of its format.
pub const PACK_FORMAT: u32 = 1;
/// The texts of a pack, and the names of its assets.
pub const BUNDLE: &str = "game.json";
/// What a signature of a pack is one of.
const WHAT: &str = "kuroko-pack";

/// Why a pack is not used.
#[derive(Debug, Error)]
pub enum PackError {
    /// `pack.json` cannot be read, or says something else than a pack's.
    #[error("its `{PACK_FILE}` cannot be read: {0}")]
    Unreadable(String),
    /// It was made for a newer player.
    #[error("it has format {0}, and this player reads {PACK_FORMAT}")]
    Format(u32),
    /// The game takes no packs.
    #[error("the game takes no packs: its `kuroko.json` has no `updates.public_key`")]
    NoKey,
    /// Nobody signed it.
    #[error("it is not signed")]
    Unsigned,
    /// Somebody else signed it, or it was changed.
    #[error("its signature is not the game's author's")]
    Signature,
    /// It belongs to another game.
    #[error("it is for the game `{0}`")]
    OtherGame(String),
    /// It belongs to other versions of the game.
    #[error("it is for version {fits} of the game, and this is {version}")]
    OtherVersion {
        /// The versions.
        fits: String,
        /// The game's.
        version: String,
    },
    /// A file is not what was signed.
    #[error("its file `{0}` is not what the author signed")]
    Changed(String),
    /// A file is gone, or the system does not give it.
    #[error("its file `{file}` cannot be read: {message}")]
    File {
        /// The file.
        file: String,
        /// The system's reason.
        message: String,
    },
}

/// What a file has to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp {
    /// Its size.
    pub size: u64,
    /// Its SHA-256; that of the index for an archive, which has those of the
    /// files in it.
    pub sha256: String,
}

/// `pack.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackInfo {
    /// [`PACK_FORMAT`].
    pub format: u32,
    /// Which pack it is. Of two with the same id the newer one counts.
    pub id: String,
    /// What the player calls it.
    pub title: String,
    /// Its version.
    pub version: Version,
    /// The id of the game.
    pub game: String,
    /// The versions of the game it can lie over.
    pub fits: VersionReq,
    /// The version it makes of the game, for a patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub makes: Option<Version>,
    /// Texts and assets of the game that are gone with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<String>,
    /// The files of the pack.
    #[serde(default)]
    pub files: BTreeMap<String, Stamp>,
    /// The author's signature of all this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<String>,
}

impl PackInfo {
    /// What is signed: everything but the signature.
    fn message(&self) -> Vec<u8> {
        let unsigned = Self {
            signature: None,
            ..self.clone()
        };
        serde_json::to_vec(&unsigned).unwrap_or_default()
    }

    /// Stamps the files in `folder`, signs, and writes [`PACK_FILE`].
    pub fn seal(mut self, folder: &Path, key: &Key) -> io::Result<Self> {
        self.files = BTreeMap::new();
        let mut folders = vec![(folder.to_owned(), String::new())];
        while let Some((at, prefix)) = folders.pop() {
            for entry in fs::read_dir(at)? {
                let entry = entry?;
                let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if entry.file_type()?.is_dir() {
                    folders.push((entry.path(), format!("{name}/")));
                } else if name != PACK_FILE {
                    let (size, mut sha256) = stamp(&entry.path())?;
                    if name == ARCHIVE {
                        sha256 = Archive::open(entry.path())?.digest().to_owned();
                    }
                    self.files.insert(name, Stamp { size, sha256 });
                }
            }
        }
        self.signature = Some(key.sign(WHAT, &self.message()));
        let mut text = serde_json::to_string_pretty(&self)?;
        text.push('\n');
        fs::write(folder.join(PACK_FILE), text)?;
        Ok(self)
    }

    /// Whether it is for this version of the game.
    pub fn check_version(&self, version: &str) -> Result<(), PackError> {
        let parsed = Version::parse(version);
        // `>=1.0` leaves out `1.1.0-beta`, unlike anybody would think.
        let parsed = parsed.map(|parsed| Version::new(parsed.major, parsed.minor, parsed.patch));
        if parsed.is_ok_and(|parsed| self.fits.matches(&parsed)) {
            return Ok(());
        }
        Err(PackError::OtherVersion {
            fits: self.fits.to_string(),
            version: version.to_owned(),
        })
    }
}

/// A pack whose signature is good.
#[derive(Debug, Clone)]
pub struct Pack {
    /// What it says of itself.
    pub info: PackInfo,
    pub(crate) folder: PathBuf,
    pub(crate) archive: Option<Archive>,
    bundle: String,
}

impl Pack {
    /// Reads the pack in `folder`: one for the game `game` that the owner of
    /// `key` signed. Which version of the game it is for is left to the
    /// caller, who may lay others over it before.
    pub fn open(folder: &Path, game: &str, key: Option<&PublicKey>) -> Result<Self, PackError> {
        let unreadable = |error: &dyn ToString| PackError::Unreadable(error.to_string());
        let text = fs::read_to_string(folder.join(PACK_FILE));
        let text = text.map_err(|error| unreadable(&error))?;
        let value: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| unreadable(&error))?;
        // A newer one may have fields that this player does not know.
        let format = value["format"].as_u64().unwrap_or_default();
        if format != u64::from(PACK_FORMAT) {
            return Err(PackError::Format(format.try_into().unwrap_or(u32::MAX)));
        }
        let info: PackInfo = serde_json::from_value(value).map_err(|error| unreadable(&error))?;
        if info.game != game {
            return Err(PackError::OtherGame(info.game));
        }
        let signature = info.signature.as_ref().ok_or(PackError::Unsigned)?;
        let key = key.ok_or(PackError::NoKey)?;
        if !key.verifies(WHAT, &info.message(), signature) {
            return Err(PackError::Signature);
        }

        let gone = |file: &str, error: &io::Error| PackError::File {
            file: file.to_owned(),
            message: error.to_string(),
        };
        for (file, stamp) in &info.files {
            let found = fs::metadata(folder.join(file)).map_err(|error| gone(file, &error))?;
            if found.len() != stamp.size {
                return Err(PackError::Changed(file.clone()));
            }
        }
        let signed = |file: &str, sha256: &str| match info.files.get(file) {
            Some(stamp) if stamp.sha256 == sha256 => Ok(()),
            _ => Err(PackError::Changed(file.to_owned())),
        };
        let bundle = fs::read(folder.join(BUNDLE)).map_err(|error| gone(BUNDLE, &error))?;
        signed(BUNDLE, &sha256(&bundle))?;
        let bundle = String::from_utf8(bundle).map_err(|error| unreadable(&error))?;
        let archive = match info.files.contains_key(ARCHIVE) {
            true => {
                let archive = Archive::open(folder.join(ARCHIVE));
                let archive = archive.map_err(|error| gone(ARCHIVE, &error))?;
                signed(ARCHIVE, archive.digest())?;
                Some(archive)
            }
            false => None,
        };
        Ok(Self {
            info,
            folder: folder.to_owned(),
            archive,
            bundle,
        })
    }

    /// The content of its [`BUNDLE`].
    pub fn bundle(&self) -> &str {
        &self.bundle
    }

    /// The packs in the folders of `places`, sorted by name; those that are
    /// none come with the name of their folder. A place that is not there has
    /// none.
    pub fn find(
        places: &[PathBuf],
        game: &str,
        key: Option<&PublicKey>,
    ) -> Vec<(String, Result<Self, PackError>)> {
        let mut found = Vec::new();
        for place in places {
            let Ok(entries) = fs::read_dir(place) else {
                continue;
            };
            let mut folders: Vec<_> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.join(PACK_FILE).is_file())
                .collect();
            folders.sort();
            found.extend(folders.into_iter().map(|folder| {
                let name = folder.file_name().unwrap_or_default();
                let name = name.to_string_lossy().into_owned();
                (name, Self::open(&folder, game, key))
            }));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info() -> PackInfo {
        PackInfo {
            format: PACK_FORMAT,
            id: "beach".to_owned(),
            title: "At the beach".to_owned(),
            version: Version::new(1, 0, 0),
            game: "com.example.game".to_owned(),
            fits: VersionReq::parse(">=1.0.0, <2").expect("versions"),
            makes: None,
            removed: Vec::new(),
            files: BTreeMap::new(),
            signature: None,
        }
    }

    #[test]
    fn only_what_the_author_signed_is_a_pack() {
        let place = tempfile::tempdir().expect("a folder");
        let folder = place.path().join("beach");
        fs::create_dir_all(folder.join("assets/video")).expect("made");
        fs::write(folder.join(BUNDLE), "{}").expect("written");
        fs::write(folder.join("assets/video/a.mp4"), "video").expect("written");
        let files = BTreeMap::from([(
            "assets/bg/a.png".to_owned(),
            folder.join("assets/video/a.mp4"),
        )]);
        Archive::write(&folder.join(ARCHIVE), &files).expect("written");
        let (key, other) = (Key::generate().expect("a"), Key::generate().expect("b"));
        let sealed = info().seal(&folder, &key).expect("sealed");
        assert_eq!(sealed.files.len(), 3);

        let open = |game: &str, key: &Key| {
            let opened = Pack::open(&folder, game, Some(&key.public()));
            opened.map_err(|error| error.to_string())
        };
        let game = "com.example.game";
        let pack = open(game, &key).expect("a pack");
        assert_eq!(pack.info, sealed);
        assert_eq!(pack.bundle(), "{}");
        assert_eq!(
            open("com.example.other", &key).expect_err("another game"),
            "it is for the game `com.example.game`"
        );
        assert_eq!(
            open(game, &other).expect_err("another key"),
            "its signature is not the game's author's"
        );
        assert!(matches!(
            Pack::open(&folder, game, None),
            Err(PackError::NoKey)
        ));

        // Anything else than what was signed.
        let signed = fs::read_to_string(folder.join(PACK_FILE)).expect("it");
        let tell = |text: &str| fs::write(folder.join(PACK_FILE), text).expect("written");
        tell(&signed.replace("<2", "<9"));
        assert!(matches!(
            Pack::open(&folder, game, Some(&key.public())),
            Err(PackError::Signature)
        ));
        let mut unsigned = sealed.clone();
        unsigned.signature = None;
        tell(&serde_json::to_string(&unsigned).expect("it is JSON"));
        assert!(matches!(
            Pack::open(&folder, game, Some(&key.public())),
            Err(PackError::Unsigned)
        ));
        tell(&signed.replace("\"format\": 1", "\"format\": 2"));
        assert!(matches!(
            Pack::open(&folder, game, Some(&key.public())),
            Err(PackError::Format(2))
        ));
        tell(&signed);
        fs::write(folder.join(BUNDLE), "[]").expect("written");
        assert_eq!(
            open(game, &key).expect_err("changed"),
            "its file `game.json` is not what the author signed"
        );
        fs::remove_file(folder.join(BUNDLE)).expect("removed");
        assert!(matches!(
            Pack::open(&folder, game, Some(&key.public())),
            Err(PackError::File { .. })
        ));
        let found = Pack::find(
            &[place.path().join("nowhere"), place.path().to_owned()],
            game,
            Some(&key.public()),
        );
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, "beach");
        assert!(found[0].1.is_err());
    }

    #[test]
    fn a_pack_says_which_versions_it_fits() {
        let info = info();
        assert!(info.check_version("1.0.0").is_ok());
        assert!(info.check_version("1.9.3-beta.1").is_ok());
        let other = info.check_version("2.0.0").expect_err("too new");
        assert_eq!(
            other.to_string(),
            "it is for version >=1.0.0, <2 of the game, and this is 2.0.0"
        );
        assert!(info.check_version("first").is_err());
    }
}
