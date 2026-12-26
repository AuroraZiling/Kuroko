//! `.cache`, the folder in a game for what Kuroko keeps for itself.
//!
//! Everything in it can be deleted: nothing about the story is only there.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// The folder's name.
pub const CACHE: &str = ".cache";

/// The folder in it for what would be lost otherwise.
pub const RECOVERED: &str = "recovered";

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
    let folder = folder(root)?.join(RECOVERED);
    fs::create_dir_all(&folder)?;
    let name = file.replace('/', "_");
    let mut place = folder.join(format!("{now}-{name}"));
    let mut count = 2;
    while place.exists() {
        place = folder.join(format!("{now}-{count}-{name}"));
        count += 1;
    }
    Ok(place)
}
