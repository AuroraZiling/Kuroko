//! `.cache`, the folder in a game for what Kuroko keeps for itself.
//!
//! Everything in it can be deleted: nothing about the story is only there.

use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// The folder's name.
pub const CACHE: &str = ".cache";

/// The folder in it for what would be lost otherwise.
pub const RECOVERED: &str = "recovered";

/// The file in it that says which file of the game each of those was: their
/// names alone do not tell `a/b.md` from `a_b.md`.
const NAMES: &str = "recovered.names";

/// The folder in the game at `root`, made when it is not there. No version
/// control sees it.
pub fn folder(root: &Path) -> io::Result<PathBuf> {
    let folder = root.join(CACHE);
    fs::create_dir_all(&folder)?;
    let ignore = folder.join(".gitignore");
    if !ignore.exists() {
        fs::write(ignore, "# Kuroko's own files.\n*\n")?;
    }
    Ok(folder)
}

/// Where a version of the game's file `file` that is about to be lost is
/// kept: in `recovered`, named by the time and the file.
pub fn recovered(root: &Path, file: &str) -> io::Result<PathBuf> {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.unwrap_or_default().as_millis();
    let cache = folder(root)?;
    let folder = cache.join(RECOVERED);
    fs::create_dir_all(&folder)?;
    let flat = file.replace('/', "_");
    let mut name = format!("{now}-{flat}");
    let mut count = 2;
    while folder.join(&name).exists() {
        name = format!("{now}-{count}-{flat}");
        count += 1;
    }
    // Keeping the version matters more than knowing later what it was.
    let names = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(cache.join(NAMES));
    _ = names.and_then(|mut names| names.write_all(format!("{name}\t{file}\n").as_bytes()));
    Ok(folder.join(name))
}

/// Which file of the game at `root` each version in `recovered` was, by the name
/// it has there. Those of before this was written down are not in it.
pub fn recovered_names(root: &Path) -> BTreeMap<String, String> {
    let names = fs::read(root.join(CACHE).join(NAMES)).unwrap_or_default();
    let names = String::from_utf8_lossy(&names);
    let names = names.lines().filter_map(|line| line.split_once('\t'));
    names
        .map(|(name, file)| (name.to_owned(), file.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_that_is_kept_is_known_by_its_file() {
        let game = tempfile::tempdir().expect("a folder");
        assert!(recovered_names(game.path()).is_empty());
        let files = ["scenes/a_b.scene.md", "scenes/a/b.scene.md"];
        for file in files {
            let kept = recovered(game.path(), file).expect("a place");
            fs::write(&kept, file).expect("written");
        }
        let names = recovered_names(game.path());
        assert_eq!(names.len(), 2);
        for (name, file) in names {
            let kept = game.path().join(CACHE).join(RECOVERED).join(name);
            assert_eq!(fs::read_to_string(kept).expect("kept"), file);
        }
    }
}
