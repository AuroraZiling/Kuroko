//! `kuroko keys`: the pair of keys an author signs updates and packs with.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context as _;
use kuroko_files::Key;
use kuroko_project::MANIFEST_FILE;
use serde::Serialize;

use crate::files;

/// The new pair.
#[derive(Debug, Clone, Serialize)]
pub struct Report {
    /// The file with the secret key.
    pub secret: String,
    /// The file with the public key.
    pub public: String,
    /// The public key, for `updates.public_key` in `kuroko.json`.
    pub public_key: String,
}

/// Writes a new pair to `<path>.secret` and `<path>.pub`.
pub fn run(path: &Path) -> anyhow::Result<Report> {
    let absolute = std::path::absolute(path)?;
    let mut folders = absolute.ancestors().skip(1);
    if let Some(game) = folders.find(|folder| folder.join(MANIFEST_FILE).is_file()) {
        anyhow::bail!(
            "`{}` is a game, and whoever gets the folder would get the key; choose another place",
            game.display()
        );
    }
    let with = |end: &str| -> anyhow::Result<PathBuf> {
        let mut name = path.file_name().context("name the pair")?.to_owned();
        name.push(end);
        let file = path.with_file_name(name);
        // Players only take what the first pair signed.
        if file.exists() {
            anyhow::bail!("`{}` is there already", file.display());
        }
        Ok(file)
    };
    let (secret, public) = (with(".secret")?, with(".pub")?);
    let key = Key::generate()?;
    files::write(&secret, format!("{}\n", key.to_text()))?;
    only_mine(&secret);
    let public_key = key.public().to_string();
    files::write(&public, format!("{public_key}\n"))?;
    Ok(Report {
        secret: files::slashes(&secret),
        public: files::slashes(&public),
        public_key,
    })
}

/// Reads the secret key in `path`.
pub fn read(path: &Path) -> anyhow::Result<Key> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("cannot read the key `{}`", path.display()))?;
    Key::parse(&text).with_context(|| format!("`{}`", path.display()))
}

#[cfg(unix)]
fn only_mine(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;

    let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
}

/// A folder of a Windows account is for that account.
#[cfg(not(unix))]
fn only_mine(_: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pair_is_made_once_and_outside_of_games() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("keys/my.game");
        let made = run(&path).expect("a pair");
        let key = read(&folder.path().join("keys/my.game.secret")).expect("a key");
        assert_eq!(key.public().to_string(), made.public_key);
        let public = fs::read_to_string(folder.path().join("keys/my.game.pub"));
        assert_eq!(public.expect("a key").trim(), made.public_key);
        let again = run(&path).expect_err("it is there");
        assert!(again.to_string().contains("is there already"), "{again}");

        fs::write(folder.path().join(MANIFEST_FILE), "{}").expect("written");
        let inside = run(&folder.path().join("keys/other")).expect_err("in a game");
        assert!(inside.to_string().contains("is a game"), "{inside}");
    }
}
