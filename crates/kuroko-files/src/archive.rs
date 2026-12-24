//! Many files in one.
//!
//! An archive begins with [`MAGIC`], the length of its index as eight bytes
//! (the lowest first), and the index as JSON. The files follow, each as it is:
//! an archive keeps the curious out of a folder, and nobody who means it.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, BufWriter, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::{damaged, hex, sha256};

/// What an export calls it.
pub const ARCHIVE: &str = "assets.pack";

const MAGIC: [u8; 8] = *b"KUROKO\0\x01";
/// The longest index that is read: a million files or so.
const LONGEST: u64 = 256 << 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    /// Where it begins, counted from the end of the index.
    at: u64,
    size: u64,
    sha256: String,
}

/// An archive on disk, with its index read.
#[derive(Debug, Clone)]
pub struct Archive {
    path: PathBuf,
    entries: BTreeMap<String, Entry>,
    /// Where the files begin.
    start: u64,
    digest: String,
}

impl Archive {
    /// Reads the index of the archive at `path`.
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        let path = path.into();
        let mut file = File::open(&path)?;
        let mut head = [0; 16];
        file.read_exact(&mut head)?;
        let (magic, length) = head.split_at(8);
        let length = u64::from_le_bytes(length.try_into().unwrap_or_default());
        if magic != MAGIC || length > LONGEST {
            return Err(damaged("this is no archive of Kuroko's, or a newer one"));
        }
        let mut index = Vec::new();
        file.take(length).read_to_end(&mut index)?;
        let digest = sha256(&index);
        let entries = serde_json::from_slice(&index).map_err(damaged)?;
        Ok(Self {
            path,
            entries,
            start: 16 + length,
            digest,
        })
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The names of its files.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Whether it has the file `name`.
    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// The SHA-256 of the file `name`.
    pub fn sha256(&self, name: &str) -> Option<&str> {
        let entry = self.entries.get(name)?;
        Some(&entry.sha256)
    }

    /// The SHA-256 of the index, which has those of all files.
    pub fn digest(&self) -> &str {
        &self.digest
    }

    /// The content of the file `name`, as it was put in.
    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let entry = self.entries.get(name).ok_or(io::ErrorKind::NotFound)?;
        let mut file = File::open(&self.path)?;
        file.seek(SeekFrom::Start(self.start.saturating_add(entry.at)))?;
        let mut bytes = Vec::new();
        file.take(entry.size).read_to_end(&mut bytes)?;
        if sha256(&bytes) != entry.sha256 {
            return Err(damaged(format!("`{name}` is damaged")));
        }
        Ok(bytes)
    }

    /// Writes an archive to `path` with `files`: the name of each, and where
    /// it is now.
    pub fn write(path: &Path, files: &BTreeMap<String, PathBuf>) -> io::Result<Self> {
        let mut entries = BTreeMap::new();
        let mut at = 0;
        for (name, file) in files {
            let (size, sha256) = stamp(file)?;
            entries.insert(name.clone(), Entry { at, size, sha256 });
            at += size;
        }
        let index = serde_json::to_vec(&entries)?;
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&MAGIC)?;
        out.write_all(&(index.len() as u64).to_le_bytes())?;
        out.write_all(&index)?;
        for (name, file) in files {
            let copied = io::copy(&mut File::open(file)?, &mut out)?;
            if copied != entries[name].size {
                return Err(damaged(format!("`{name}` changed meanwhile")));
            }
        }
        out.flush()?;
        Ok(Self {
            path: path.to_owned(),
            entries,
            start: 16 + index.len() as u64,
            digest: sha256(&index),
        })
    }
}

/// How large the file at `path` is, and its SHA-256.
pub(crate) fn stamp(path: &Path) -> io::Result<(u64, String)> {
    let mut hash = Sha256::new();
    let mut file = BufReader::with_capacity(1 << 16, File::open(path)?);
    let mut size = 0;
    let mut part = vec![0; 1 << 16];
    loop {
        let read = file.read(&mut part)?;
        if read == 0 {
            return Ok((size, hex(&hash.finalize())));
        }
        hash.update(&part[..read]);
        size += read as u64;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_come_out_as_they_went_in() {
        let folder = tempfile::tempdir().expect("a folder");
        let mut files = BTreeMap::new();
        for (name, content) in [
            ("assets/bg/a.png", "a picture"),
            ("b.ogg", ""),
            ("凛.ogg", "x"),
        ] {
            let path = folder.path().join(files.len().to_string());
            std::fs::write(&path, content).expect("a file");
            files.insert(name.to_owned(), path);
        }
        let path = folder.path().join(ARCHIVE);
        let written = Archive::write(&path, &files).expect("an archive");
        let archive = Archive::open(&path).expect("an archive");
        assert_eq!(archive.digest(), written.digest());
        assert_eq!(
            archive.names().collect::<Vec<_>>(),
            ["assets/bg/a.png", "b.ogg", "凛.ogg"]
        );
        for archive in [&archive, &written] {
            assert_eq!(archive.read("assets/bg/a.png").expect("it"), b"a picture");
            assert_eq!(archive.read("b.ogg").expect("it"), b"");
            assert_eq!(archive.read("凛.ogg").expect("it"), b"x");
            assert_eq!(
                archive.read("c").expect_err("nothing").kind(),
                io::ErrorKind::NotFound
            );
        }
        assert_eq!(archive.sha256("凛.ogg"), Some(sha256(b"x").as_str()));

        // The last byte is the last file's.
        let mut bytes = std::fs::read(&path).expect("it");
        *bytes.last_mut().expect("a byte") = b'y';
        std::fs::write(&path, &bytes).expect("written");
        assert!(archive.read("凛.ogg").is_err());
        assert!(archive.read("assets/bg/a.png").is_ok());
        bytes[0] = b'X';
        std::fs::write(&path, &bytes).expect("written");
        assert!(Archive::open(&path).is_err());
    }
}
