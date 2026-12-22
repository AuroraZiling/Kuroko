//! Writing and copying files.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;

/// Writes `content`, and the folders on the way.
pub(crate) fn write(path: &Path, content: impl AsRef<[u8]>) -> anyhow::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder `{}`", folder.display()))?;
    }
    fs::write(path, content).with_context(|| format!("cannot write `{}`", path.display()))
}

/// Writes `content` unless the file has it already, so that tools that watch
/// times see only real changes.
pub(crate) fn write_changed(path: &Path, content: impl AsRef<[u8]>) -> anyhow::Result<()> {
    if fs::read(path).is_ok_and(|old| old == content.as_ref()) {
        return Ok(());
    }
    write(path, content)
}

/// Every file under `folder`, relative to it and sorted. Names that start
/// with a dot are left out.
pub(crate) fn list(folder: &Path) -> anyhow::Result<Vec<PathBuf>> {
    fn walk(root: &Path, at: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
        for entry in fs::read_dir(root.join(at))? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = at.join(entry.file_name());
            if entry.path().is_dir() {
                walk(root, &path, files)?;
            } else {
                files.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(folder, Path::new(""), &mut files)
        .with_context(|| format!("cannot read `{}`", folder.display()))?;
    files.sort();
    Ok(files)
}

/// Copies every file of `from` into `to`.
pub(crate) fn copy_all(from: &Path, to: &Path) -> anyhow::Result<()> {
    for file in list(from)? {
        copy(&from.join(&file), &to.join(&file))?;
    }
    Ok(())
}

/// Copies one file, its permissions included.
pub(crate) fn copy(from: &Path, to: &Path) -> anyhow::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder `{}`", folder.display()))?;
    }
    fs::copy(from, to)
        .with_context(|| format!("cannot copy `{}` to `{}`", from.display(), to.display()))?;
    Ok(())
}

/// `path` with forward slashes.
pub(crate) fn slashes(path: &Path) -> String {
    let path = path.to_string_lossy();
    match cfg!(windows) {
        true => path.replace('\\', "/"),
        // Elsewhere a backslash is a character of a name.
        false => path.into_owned(),
    }
}
