//! Writing and copying files.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use anyhow::Context as _;

/// Writes `content`, and the folders on the way. See [`replace`].
pub fn write(path: &Path, content: impl AsRef<[u8]>) -> anyhow::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder `{}`", folder.display()))?;
    }
    replace(path, content.as_ref()).with_context(|| format!("cannot write `{}`", path.display()))
}

/// Gives the file at `path` this content, all of it or none: when the program or
/// the computer stops half way, or the disk is full, the file is as it was.
///
/// The content goes to a file next to it, whose name starts with a dot so that
/// nobody takes it for one of the game, and takes the old one's place.
pub fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    static WRITTEN: AtomicU32 = AtomicU32::new(0);

    // A link stays one: what it points to is replaced.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let old = fs::metadata(&path).ok();
    if (old.as_ref()).is_some_and(|old| old.permissions().readonly()) {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "the file is read-only",
        ));
    }
    let name = path.file_name().ok_or(ErrorKind::InvalidInput)?;
    let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
    let name = format!(
        ".{}.{}-{number}.tmp",
        name.to_string_lossy(),
        std::process::id()
    );
    let new = path.with_file_name(name);
    let made = || {
        let mut file = File::create(&new)?;
        file.write_all(content)?;
        if let Some(old) = old {
            file.set_permissions(old.permissions())?;
        }
        // Else the name could reach the disk before the content does.
        file.sync_all()?;
        drop(file);
        rename(&new, &path)
    };
    made().inspect_err(|_| _ = fs::remove_file(&new))
}

/// Renames a file or a folder. On Windows neither can be renamed, nor a file
/// replaced, while another program reads it, as virus scanners do for a moment
/// with files that are new.
pub fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..10 {
        match fs::rename(from, to) {
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
    fs::rename(from, to)
}

/// Writes `content` unless the file has it already, so that tools that watch
/// times see only real changes.
pub fn write_changed(path: &Path, content: impl AsRef<[u8]>) -> anyhow::Result<()> {
    if fs::read(path).is_ok_and(|old| old == content.as_ref()) {
        return Ok(());
    }
    write(path, content)
}

/// Every file under `folder`, relative to it and sorted. Names that start
/// with a dot are left out.
pub fn list(folder: &Path) -> anyhow::Result<Vec<PathBuf>> {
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
pub fn copy_all(from: &Path, to: &Path) -> anyhow::Result<()> {
    for file in list(from)? {
        copy(&from.join(&file), &to.join(&file))?;
    }
    Ok(())
}

/// Copies one file, its permissions included.
pub fn copy(from: &Path, to: &Path) -> anyhow::Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder `{}`", folder.display()))?;
    }
    fs::copy(from, to)
        .with_context(|| format!("cannot copy `{}` to `{}`", from.display(), to.display()))?;
    Ok(())
}

/// `path` with forward slashes.
pub fn slashes(path: &Path) -> String {
    let path = path.to_string_lossy();
    match cfg!(windows) {
        true => path.replace('\\', "/"),
        // Elsewhere a backslash is a character of a name.
        false => path.into_owned(),
    }
}

/// Where the game at `root` has `file`, if that path stays inside the game.
pub fn inside(root: &Path, file: &str) -> Option<PathBuf> {
    let inside = !file.is_empty()
        && !file.contains(':')
        && file
            .split('/')
            .all(|part| !part.is_empty() && !matches!(part, "." | "..") && !part.contains('\\'));
    inside.then(|| root.join(file))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(folder: &Path) -> Vec<String> {
        let names = fs::read_dir(folder).expect("a folder");
        let names = names.map(|entry| entry.expect("an entry").file_name());
        let mut names: Vec<_> = names
            .map(|name| name.into_string().expect("text"))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_is_replaced_as_a_whole() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("scenes/a.scene.md");
        write(&file, "one").expect("written");
        write(&file, "two").expect("written again");
        assert_eq!(fs::read_to_string(&file).expect("text"), "two");
        assert_eq!(names(&folder.path().join("scenes")), ["a.scene.md"]);
    }

    #[test]
    fn a_write_that_fails_leaves_the_file() {
        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("a.md");
        write(&file, "one").expect("written");
        let set = |readonly| {
            let mut permissions = fs::metadata(&file).expect("a file").permissions();
            permissions.set_readonly(readonly);
            fs::set_permissions(&file, permissions).expect("set");
        };
        set(true);
        write(&file, "two").expect_err("it is read-only");
        set(false);
        assert_eq!(fs::read_to_string(&file).expect("text"), "one");
        // A folder has the name.
        fs::create_dir(folder.path().join("b.md")).expect("a folder");
        write(&folder.path().join("b.md"), "two").expect_err("it is a folder");
        assert_eq!(names(folder.path()), ["a.md", "b.md"]);
    }

    #[cfg(windows)]
    #[test]
    fn a_file_another_program_reads_is_waited_for() {
        use std::os::windows::fs::OpenOptionsExt as _;

        let folder = tempfile::tempdir().expect("a folder");
        let file = folder.path().join("a.md");
        write(&file, "one").expect("written");
        // Shared for reading alone, as some editors and scanners have it.
        let held = File::options()
            .read(true)
            .share_mode(1)
            .open(&file)
            .expect("open");
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(250));
            drop(held);
        });
        write(&file, "two").expect("written in the end");
        release.join().expect("released");
        assert_eq!(fs::read_to_string(&file).expect("text"), "two");
    }

    #[cfg(unix)]
    #[test]
    fn links_and_rights_stay() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};

        let folder = tempfile::tempdir().expect("a folder");
        let (file, link) = (folder.path().join("a.md"), folder.path().join("b.md"));
        write(&file, "one").expect("written");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).expect("set");
        symlink(&file, &link).expect("a link");
        write(&link, "two").expect("written");
        assert_eq!(fs::read_to_string(&file).expect("text"), "two");
        assert!(fs::symlink_metadata(&link).expect("a link").is_symlink());
        assert_eq!(
            fs::metadata(&file).expect("a file").permissions().mode() & 0o777,
            0o640
        );
    }
}
