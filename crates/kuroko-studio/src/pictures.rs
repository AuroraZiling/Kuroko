//! Pictures and models that were made again while the Studio is open.
//!
//! NSH keeps a picture by the real path of its file for as long as the program
//! runs, whatever is in the file by then, and the stage keeps models so. One that was replaced is therefore
//! shown from a copy, whose folder says which version it is.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use kuroko_project::AssetKind;
use kuroko_tools::cache;

/// The folder of the copies, in the one for the Studio's own files.
const COPIES: &str = "pictures";

/// The pictures that were replaced since the program was started, as long as
/// NSH may have the ones of before.
static REPLACED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// When a file was written, and how long it is: two versions differ in it.
pub(crate) type Stamp = (SystemTime, u64);

/// The stamp of the file at `path`, if there is one.
pub(crate) fn stamp(path: &Path) -> Option<Stamp> {
    let about = fs::metadata(path).ok()?;
    Some((about.modified().ok()?, about.len()))
}

/// Remembers that the picture or the model at `path` is not the one of before.
/// Other files are none of its business. A model of several files keeps its
/// place, as it finds the others from there.
pub(crate) fn replaced(path: &Path) {
    let extension = path.extension().and_then(|extension| extension.to_str());
    let is_kept = extension.is_some_and(|extension| {
        let extension = extension.to_ascii_lowercase();
        AssetKind::Bg.extensions().contains(&extension.as_str())
            || ["inp", "inx"].contains(&extension.as_str())
    });
    if is_kept {
        known().insert(path.to_owned());
    }
}

/// Whether the picture at `path` was replaced.
pub(crate) fn was_replaced(path: &Path) -> bool {
    known().contains(path)
}

/// Copies this version of the picture `file` of the game in `root` into
/// `cache`, the Studio's folder there. Returns where the copy is.
pub(crate) fn copy(root: &Path, cache: &Path, file: &str, stamp: Stamp) -> io::Result<PathBuf> {
    let written = stamp.0.duration_since(UNIX_EPOCH).unwrap_or_default();
    let version = format!("{:x}-{:x}", written.as_nanos(), stamp.1);
    let copy = cache.join(COPIES).join(version).join(file);
    if !copy.exists() {
        fs::create_dir_all(copy.parent().unwrap_or(cache))?;
        fs::copy(root.join(file), &copy)?;
    }
    Ok(copy)
}

/// Where the picture `file` of the game in `root` is read from by somebody who
/// has not opened the game.
pub(crate) fn shown(root: &Path, file: &str) -> PathBuf {
    let path = root.join(file);
    if !was_replaced(&path) {
        return path;
    }
    let copied =
        stamp(&path).and_then(|stamp| copy(root, &cache::folder(root).ok()?, file, stamp).ok());
    copied.unwrap_or(path)
}

/// Throws the copies in `cache` away.
pub(crate) fn clear(cache: &Path) {
    // The next version has another name: one that stays does no harm.
    let _ = fs::remove_dir_all(cache.join(COPIES));
}

fn known() -> MutexGuard<'static, BTreeSet<PathBuf>> {
    REPLACED.lock().unwrap_or_else(PoisonError::into_inner)
}
