//! Finding the player that an export is made of.
//!
//! A release of Kuroko has one folder per target next to the program, in
//! `players/`: the player as `nsh package` leaves it. One that is not there
//! is fetched from where the release is. A program built in a checkout of
//! Kuroko packages the player when it is needed, and keeps it in
//! `target/kuroko-players/`: a quick one while Kuroko is worked on, and the
//! one that players get for what is published.

use std::cell::Cell;
use std::fs::{File, TryLockError};
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};
use std::{env, fs, thread};

use anyhow::Context as _;
use serde::{Deserialize, Serialize};

use crate::{Progress, beside, fetch};

/// Names the folder with the players, for those kept elsewhere.
const PLAYERS_VARIABLE: &str = "KUROKO_PLAYERS";

/// How long until somebody who waits for a player looks again.
const AGAIN: Duration = Duration::from_millis(20);

/// Crates and packages whose changes leave the player as it is.
const NOT_IN_THE_PLAYER: &[&str] = &[
    "kuroko-bindgen",
    "kuroko-cli",
    "kuroko-mcp",
    "kuroko-studio",
    "kuroko-studio-ui",
    "kuroko-tools",
    "xtask",
];

/// Where an exported game runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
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

/// How much the compiler does for a player that is packaged here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Finish {
    /// Optimized crate by crate, and only what changed is compiled again: for
    /// trying things out. It is larger and a little slower.
    Quick,
    /// Optimized as a whole, which takes minutes after every change.
    Full,
}

impl Finish {
    /// What fits this program: one that is not optimized itself is for working
    /// on Kuroko.
    fn own() -> Self {
        match cfg!(debug_assertions) {
            true => Finish::Quick,
            false => Finish::Full,
        }
    }

    /// The name of the folder of such a player for `target`.
    fn folder(self, target: Target) -> String {
        match self {
            Finish::Quick => format!("{}-quick", target.name()),
            Finish::Full => target.name().to_owned(),
        }
    }

    /// What Cargo is told beside the profile that `nsh package` builds with.
    fn settings(self, target: Target) -> Vec<(String, &'static str)> {
        let profile = match target {
            Target::Web => "WEB",
            Target::Windows | Target::Macos | Target::Linux => "RUNNER",
        };
        let quick = [
            ("LTO", "off"),
            ("CODEGEN_UNITS", "16"),
            ("INCREMENTAL", "true"),
        ];
        match self {
            Finish::Quick => quick
                .map(|(name, value)| (format!("CARGO_PROFILE_{profile}_{name}"), value))
                .to_vec(),
            Finish::Full => Vec::new(),
        }
    }
}

/// The folder of a prebuilt player. Nobody replaces the player while this is
/// kept.
#[derive(Debug)]
pub struct Prebuilt {
    folder: PathBuf,
    _reading: Option<File>,
}

impl Deref for Prebuilt {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.folder
    }
}

/// Where players may be.
fn places() -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(folder) = env::var_os(PLAYERS_VARIABLE) {
        places.push(PathBuf::from(folder));
    }
    places.extend(beside::places("players"));
    places
}

/// The targets there is a player for, or a way to get one: a release brings
/// or fetches them, and a checkout of Kuroko packages those of this system.
pub fn offered() -> Vec<Target> {
    offered_in(&places())
}

fn offered_in(places: &[PathBuf]) -> Vec<Target> {
    let mut targets = Target::ALL.to_vec();
    // With a list that cannot be read, exporting says so.
    targets.retain(|target| !matches!(way(places, *target), Ok(None)));
    targets
}

/// The prebuilt player for `target`. While Kuroko is worked on, one that is
/// packaged here is a quick one: see [`find_for_release`].
pub fn find(progress: Progress<'_>, target: Target) -> anyhow::Result<Prebuilt> {
    find_in(progress, &places(), fetch::cache(), target, Finish::own())
}

/// The prebuilt player for `target` as it is published: one that is packaged
/// here is optimized as a whole, whatever this program is itself.
pub fn find_for_release(progress: Progress<'_>, target: Target) -> anyhow::Result<Prebuilt> {
    find_in(progress, &places(), fetch::cache(), target, Finish::Full)
}

/// The same in these places, with `cache` for one that is fetched.
fn find_in(
    progress: Progress<'_>,
    places: &[PathBuf],
    cache: Option<PathBuf>,
    target: Target,
    finish: Finish,
) -> anyhow::Result<Prebuilt> {
    match way(places, target)? {
        Some(Way::Here(folder)) => Ok(Prebuilt {
            folder,
            _reading: None,
        }),
        Some(Way::Fetch(source)) => one_at_a_time(
            progress,
            &cache.context("this account has no folder to keep the player in")?,
            target,
            target.name(),
            || true,
            |player| source.fetch(progress, target, player),
        ),
        Some(Way::Build(checkout)) => build(progress, &checkout, target, finish),
        None => {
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
    }
}

/// How to get a player.
enum Way {
    /// It is in this folder.
    Here(PathBuf),
    /// It is where the release was published.
    Fetch(fetch::Source),
    /// This checkout of Kuroko has its source.
    Build(PathBuf),
}

fn way(places: &[PathBuf], target: Target) -> anyhow::Result<Option<Way>> {
    let mut folders = places.iter().map(|place| place.join(target.name()));
    if let Some(folder) = folders.find(|folder| folder.is_dir()) {
        return Ok(Some(Way::Here(folder)));
    }
    // A release comes first: it takes the player it was published with, also
    // on a computer that has the source.
    if let Some(source) = fetch::Source::find(places)? {
        return Ok(Some(Way::Fetch(source)));
    }
    Ok(checkout().filter(|_| target.builds_here()).map(Way::Build))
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
fn build(
    progress: Progress<'_>,
    checkout: &Path,
    target: Target,
    finish: Finish,
) -> anyhow::Result<Prebuilt> {
    let players = checkout.join("target/kuroko-players");
    let name = finish.folder(target);
    let stamp = players.join(format!("{name}.stamp"));
    let fresh = || {
        let changed = ["packages", "crates", "Cargo.lock"]
            .iter()
            .filter_map(|part| newest(&checkout.join(part)))
            .max();
        let packaged = fs::metadata(&stamp).and_then(|stamp| stamp.modified()).ok();
        packaged > changed
    };
    one_at_a_time(progress, &players, target, &name, fresh, |player| {
        package(progress, checkout, target, finish, player, &stamp)
    })
}

/// The player for `target` in the folder `name` of `players`, which `package`
/// puts there unless it is `fresh`. Several programs that ask at once, such as
/// two Studios and an export, wait for the one that packages it, also for one
/// of another [`Finish`]: Cargo leaves both programs in the same place.
fn one_at_a_time(
    progress: Progress<'_>,
    players: &Path,
    target: Target,
    name: &str,
    fresh: impl Fn() -> bool,
    package: impl FnOnce(&Path) -> anyhow::Result<()>,
) -> anyhow::Result<Prebuilt> {
    fs::create_dir_all(players)?;
    let folder = players.join(name);
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(players.join(format!("{}.lock", target.name())))?;
    let waits = Cell::new(false);
    let free = |tried: Result<(), TryLockError>| match tried {
        Ok(()) => Ok(true),
        Err(TryLockError::WouldBlock) => {
            if !waits.replace(true) {
                progress("Waiting for another Kuroko that gets the player ready");
            }
            Ok(false)
        }
        Err(TryLockError::Error(error)) => Err(error),
    };
    loop {
        if !free(lock.try_lock_shared())? {
            lock.lock_shared()?;
        }
        if folder.is_dir() && fresh() {
            break;
        }
        lock.unlock()?;
        if free(lock.try_lock())? {
            // Another one that waited as well may have been first.
            if !(folder.is_dir() && fresh()) {
                package(&folder)?;
            }
            lock.unlock()?;
            lock.lock_shared()?;
            break;
        }
        // Either somebody uses the old one, or somebody else was quicker. Who
        // waited here for the lock would wait until nobody uses the new one.
        thread::sleep(AGAIN);
    }
    Ok(Prebuilt {
        folder,
        _reading: Some(lock),
    })
}

/// Packages the player into the folder `player`, and dates `stamp`.
fn package(
    progress: Progress<'_>,
    checkout: &Path,
    target: Target,
    finish: Finish,
    player: &Path,
    stamp: &Path,
) -> anyhow::Result<()> {
    progress(&match finish {
        Finish::Quick => format!(
            "Packaging a quick player for {}, not one to publish (a few minutes the first time)",
            target.name()
        ),
        Finish::Full => format!("Packaging the player for {} (a few minutes)", target.name()),
    });
    let began = SystemTime::now();
    let folder = player.with_file_name(format!(".{}", finish.folder(target)));
    if folder.is_dir() {
        fs::remove_dir_all(&folder)?;
    }
    let mut command = beside::nsh();
    command
        .args(["package", "--target", target.name(), "-o"])
        .arg(&folder)
        .envs(finish.settings(target))
        .current_dir(checkout.join("packages/kuroko-player-ui"));
    if target == Target::Web {
        command.env("NSH_WASM_BINDGEN", bindgen(checkout)?);
        if let Some(path) = path_with_clang() {
            command.env("PATH", path);
        }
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
        fs::remove_dir_all(player)?;
    }
    fs::rename(made, player)?;
    fs::remove_dir_all(&folder)?;
    fs::write(stamp, "")?;
    // What changed while it was packaged is not in it.
    File::options()
        .write(true)
        .open(stamp)?
        .set_modified(began)?;
    Ok(())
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

/// The program that writes the JavaScript with which the web player's stage
/// calls the browser: `kuroko-bindgen` of the `checkout`, built if it is not.
fn bindgen(checkout: &Path) -> anyhow::Result<PathBuf> {
    let built = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--release", "--package", "kuroko-bindgen"])
        .args(["--message-format", "json-render-diagnostics"])
        .current_dir(checkout)
        .output()
        .context("packaging the player needs the `cargo` command")?;
    let said = String::from_utf8_lossy(&built.stdout);
    let programs = said
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok());
    let mut programs = programs.filter_map(|line| Some(line["executable"].as_str()?.into()));
    programs.next().with_context(|| {
        let why = String::from_utf8_lossy(&built.stderr);
        format!("`kuroko-bindgen` could not be built:\n{}", why.trim())
    })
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

#[cfg(test)]
mod tests {
    use std::{
        sync::{
            Barrier,
            atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst},
        },
        thread,
        time::Duration,
    };

    use super::*;

    /// The source these tests are built from is here, and the web's player
    /// can be packaged everywhere.
    #[test]
    fn a_release_fetches_its_player_and_builds_none() {
        let place = tempfile::tempdir().expect("a folder");
        let source = r#"{"url": "ftp://example.com/", "public_key": ""}"#;
        crate::files::write(&place.path().join("players/source.json"), source).expect("written");
        let (places, cache) = ([place.path().join("players")], place.path().join("cache"));
        let cache = Some(cache);
        let find = || find_in(&|_| {}, &places, cache.clone(), Target::Web, Finish::Quick);
        let error = find().expect_err("no address to fetch from").to_string();
        assert!(error.contains("ftp://example.com/"), "{error}");
        fs::create_dir(places[0].join("web")).expect("a folder");
        let found = find().expect("the player beside the program");
        assert_eq!(*found, places[0].join("web"));
    }

    #[test]
    fn a_release_offers_every_system_and_a_checkout_its_own() {
        let place = tempfile::tempdir().expect("a folder");
        let places = [place.path().to_owned()];
        let own = Target::ALL
            .into_iter()
            .filter(|target| target.builds_here());
        assert_eq!(offered_in(&places), own.collect::<Vec<_>>());
        let source = r#"{"url": "https://example.com/", "public_key": ""}"#;
        fs::write(place.path().join("source.json"), source).expect("written");
        assert_eq!(offered_in(&places), Target::ALL);
    }

    #[test]
    fn a_player_is_packaged_once_for_all_who_ask() {
        let players = tempfile::tempdir().expect("a folder");
        let (packaged, begin) = (AtomicUsize::new(0), Barrier::new(4));
        let fresh = || packaged.load(SeqCst) > 0;
        let ask = || {
            begin.wait();
            one_at_a_time(
                &|_| {},
                players.path(),
                Target::Web,
                "web",
                fresh,
                |player| {
                    fs::create_dir(player)?;
                    thread::sleep(Duration::from_millis(50));
                    fs::write(player.join("app"), "whole")?;
                    packaged.fetch_add(1, SeqCst);
                    Ok(())
                },
            )
        };
        thread::scope(|scope| {
            let asked: Vec<_> = (0..4).map(|_| scope.spawn(ask)).collect();
            let asked = asked.into_iter().map(|one| one.join().expect("it ends"));
            // Whoever has it keeps it: nobody waits until it is put away.
            let players: Vec<_> = asked.map(|one| one.expect("a player")).collect();
            for player in &players {
                let app = fs::read_to_string(player.join("app")).expect("the app");
                assert_eq!(app, "whole");
            }
        });
        assert_eq!(packaged.load(SeqCst), 1);
    }

    #[test]
    fn a_player_in_use_is_not_replaced() {
        let players = tempfile::tempdir().expect("a folder");
        let replaced = AtomicBool::new(false);
        let ask = |fresh: bool| {
            let package = |player: &Path| {
                fs::create_dir_all(player)?;
                replaced.store(!fresh, SeqCst);
                Ok(())
            };
            one_at_a_time(
                &|_| {},
                players.path(),
                Target::Web,
                "web",
                || fresh,
                package,
            )
        };
        let used = ask(true).expect("a player");
        thread::scope(|scope| {
            let newer = scope.spawn(|| ask(false).expect("a player"));
            thread::sleep(Duration::from_millis(100));
            assert!(!replaced.load(SeqCst));
            drop(used);
            newer.join().expect("it ends");
        });
        assert!(replaced.load(SeqCst));
    }

    #[test]
    fn a_failure_leaves_the_way_free() {
        let players = tempfile::tempdir().expect("a folder");
        let ask = |fails: bool| {
            one_at_a_time(
                &|_| {},
                players.path(),
                Target::Web,
                "web",
                || true,
                |player| {
                    anyhow::ensure!(!fails, "no compiler");
                    Ok(fs::create_dir(player)?)
                },
            )
        };
        assert!(ask(true).is_err());
        assert!(ask(false).is_ok());
    }
}
