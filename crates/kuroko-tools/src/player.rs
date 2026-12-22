//! Finding the player that an export is made of.
//!
//! A release of Kuroko has one folder per target next to the program, in
//! `players/`: the player as `nsh package` leaves it. In a checkout of
//! Kuroko the player is packaged when it is needed, and kept in
//! `target/kuroko-players/`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;
use std::{env, fs};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::Progress;

/// Names the folder with the players, for those kept elsewhere.
const PLAYERS_VARIABLE: &str = "KUROKO_PLAYERS";

/// Crates and packages whose changes leave the player as it is.
const NOT_IN_THE_PLAYER: &[&str] = &[
    "kuroko-cli",
    "kuroko-mcp",
    "kuroko-studio",
    "kuroko-studio-ui",
    "kuroko-tools",
];

/// Where an exported game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    /// A folder for any web server
    Web,
    /// A folder with a program for Windows
    Windows,
    /// An app for macOS
    Macos,
    /// A folder with a program for Linux
    Linux,
}

impl Target {
    /// Every target.
    pub const ALL: [Self; 4] = [Self::Web, Self::Windows, Self::Macos, Self::Linux];

    /// Its name, as NSH spells it.
    pub fn name(self) -> &'static str {
        match self {
            Target::Web => "web",
            Target::Windows => "windows",
            Target::Macos => "macos",
            Target::Linux => "linux",
        }
    }

    /// Whether `nsh package` can make a player for it here.
    pub fn builds_here(self) -> bool {
        self == Target::Web || self.name() == env::consts::OS
    }
}

/// The folder of the prebuilt player for `target`.
pub fn find(progress: Progress<'_>, target: Target) -> anyhow::Result<PathBuf> {
    let mut places = Vec::new();
    if let Some(folder) = env::var_os(PLAYERS_VARIABLE) {
        places.push(PathBuf::from(folder));
    }
    let program = env::current_exe()?;
    places.extend(program.parent().map(|folder| folder.join("players")));
    for place in &places {
        let player = place.join(target.name());
        if player.is_dir() {
            return Ok(player);
        }
    }
    if let Some(checkout) = checkout()
        && target.builds_here()
    {
        return build(progress, &checkout, target);
    }
    let looked: Vec<_> = places
        .iter()
        .map(|place| place.display().to_string())
        .collect();
    anyhow::bail!(
        "there is no player for {} (looked in {}); set {PLAYERS_VARIABLE} to the folder that has `{}/`",
        target.name(),
        looked.join(", "),
        target.name(),
    )
}

/// The checkout of Kuroko this program was built in, if it is still there.
fn checkout() -> Option<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .ok()?;
    root.join("packages/kuroko-player-ui/nsh.json")
        .is_file()
        .then(|| plain(root))
}

/// Windows' long form of a path (`\\?\`) is not one every tool takes.
fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(short) => PathBuf::from(short),
        None => path,
    }
}

/// Packages the player, unless nothing changed since it was last.
fn build(progress: Progress<'_>, checkout: &Path, target: Target) -> anyhow::Result<PathBuf> {
    let players = checkout.join("target/kuroko-players");
    let player = players.join(target.name());
    let stamp = players.join(format!("{}.stamp", target.name()));
    let changed = ["packages", "crates", "Cargo.lock"]
        .iter()
        .filter_map(|part| newest(&checkout.join(part)))
        .max();
    let packaged = fs::metadata(&stamp).and_then(|stamp| stamp.modified()).ok();
    if player.is_dir() && packaged > changed {
        return Ok(player);
    }
    progress(&format!(
        "Packaging the player for {} (a few minutes the first time)",
        target.name()
    ));
    let began = SystemTime::now();
    let folder = players.join(format!(".{}", target.name()));
    if folder.is_dir() {
        fs::remove_dir_all(&folder)?;
    }
    let mut command = Command::new("nsh");
    command
        .args(["package", "--target", target.name(), "-o"])
        .arg(&folder)
        .current_dir(checkout.join("packages/kuroko-player-ui"));
    if target == Target::Web
        && let Some(path) = path_with_clang()
    {
        command.env("PATH", path);
    }
    let finished = command
        .output()
        .context("packaging the player needs the `nsh` command")?;
    if !finished.status.success() {
        let said = String::from_utf8_lossy(&finished.stderr);
        anyhow::bail!("the player could not be packaged:\n{}", said.trim());
    }
    // `nsh package` writes the app's folder, and archives of it beside.
    let made = fs::read_dir(&folder)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.is_dir())
        .context("`nsh package` left no player")?;
    if player.is_dir() {
        fs::remove_dir_all(&player)?;
    }
    fs::rename(made, &player)?;
    fs::remove_dir_all(&folder)?;
    fs::write(&stamp, "")?;
    // What changed while it was packaged is not in it.
    fs::File::options()
        .write(true)
        .open(&stamp)?
        .set_modified(began)?;
    Ok(player)
}

/// When the newest source under `path` was written.
fn newest(path: &Path) -> Option<SystemTime> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.is_file() {
        return metadata.modified().ok();
    }
    fs::read_dir(path)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            // Generated folders, and code that is not in the player.
            !name.to_string_lossy().starts_with('.')
                && !["target", "tests", "nsh.lock"]
                    .iter()
                    .chain(NOT_IN_THE_PLAYER)
                    .any(|part| name == *part)
        })
        .filter_map(|entry| newest(&entry.path()))
        .max()
}

/// The search path with LLVM's folder, where its installer for Windows left
/// it out: the C code in the web player needs `clang`.
fn path_with_clang() -> Option<std::ffi::OsString> {
    let path = env::var_os("PATH")?;
    let clang = Path::new(r"C:\Program Files\LLVM\bin");
    let known = env::split_paths(&path).any(|folder| folder.join("clang.exe").is_file());
    if known || !clang.join("clang.exe").is_file() {
        return None;
    }
    env::join_paths(env::split_paths(&path).chain([clang.to_path_buf()])).ok()
}
