//! A player for one game that is still being written.
//!
//! It is the program an export would make, kept in the game's build folder.
//! It reads the game where it is written, so that only its own screens have
//! to be compiled before it starts.

use std::{
    fs,
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use kuroko_project::Manifest;

use crate::{
    Finding, Game, Progress, export, files,
    player::{self, Target},
    ui::{BUILD_FOLDER, UiProject},
};

/// Says what the program was made from.
const STAMP: &str = "playtest.txt";

/// What came of preparing a playtest.
#[derive(Debug, Clone)]
pub enum Prepared {
    /// The program to run.
    Ready(PathBuf),
    /// What keeps the game from being played.
    Errors(Vec<Finding>),
}

/// The target whose programs run here.
pub fn target() -> Target {
    if cfg!(windows) {
        Target::Windows
    } else if cfg!(target_os = "macos") {
        Target::Macos
    } else {
        Target::Linux
    }
}

/// Makes the program that plays the game in `dir`, or finds the last one
/// again. None may still be running.
pub fn prepare(progress: Progress<'_>, dir: &Path) -> anyhow::Result<Prepared> {
    let game = Game::open(dir)?;
    let mut errors = game.errors();
    if !errors.is_empty() {
        return Ok(Prepared::Errors(errors));
    }
    let ui = UiProject::prepare(&game, dir)?;
    let player = player::find(progress, target())?;
    let manifest = &game.project().manifest;
    let stamp = stamp(
        manifest,
        &player,
        ui.is_some().then(|| dir.join("ui")).as_deref(),
    )?;
    let out = std::path::absolute(dir)?
        .join(BUILD_FOLDER)
        .join("playtest");
    let made = fs::read_to_string(out.join(STAMP)).unwrap_or_default();
    if let Some((before, program)) = made.split_once('\n')
        && before == stamp
        && out.join(program).exists()
    {
        return Ok(Prepared::Ready(out.join(program)));
    }
    if let Some(ui) = &ui {
        progress("Compiling the game's own screens");
        let (found, _) = ui.check()?;
        errors.extend(found.into_iter().filter(Finding::is_error));
        if !errors.is_empty() {
            return Ok(Prepared::Errors(errors));
        }
    }
    progress("Preparing the player");
    if out.is_dir() {
        fs::remove_dir_all(&out)?;
    }
    let program = export::program(manifest, &player, &out, target(), ui.as_ref())?;
    files::write(
        &out.join(STAMP),
        format!("{stamp}\n{}", files::slashes(&program)),
    )?;
    Ok(Prepared::Ready(out.join(program)))
}

/// Differs when the program would.
fn stamp(manifest: &Manifest, player: &Path, ui: Option<&Path>) -> anyhow::Result<String> {
    let mut hasher = DefaultHasher::new();
    (&manifest.id, &manifest.title, &manifest.version).hash(&mut hasher);
    player.hash(&mut hasher);
    for file in files::list(player)? {
        let about = fs::metadata(player.join(&file))?;
        let time = about.modified()?.duration_since(UNIX_EPOCH);
        (file, about.len(), time.unwrap_or_default()).hash(&mut hasher);
    }
    if let Some(ui) = ui {
        for file in files::list(ui)? {
            let content = fs::read(ui.join(&file))?;
            (file, content).hash(&mut hasher);
        }
    }
    Ok(format!("{:016x}", hasher.finish()))
}
