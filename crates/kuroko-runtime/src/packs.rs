//! Packs of extra content and patches, laid over a game as it is opened.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use kuroko_files::{GameFiles, Layer, PACK_FILE, Pack, PackError, PublicKey};
use kuroko_project::{BUNDLE_FORMAT, MANIFEST_FILE, Manifest, ProjectBundle};
use semver::Version;

use crate::game::{PackProblem, PackProblemKind, PackState};

/// The folder of packs, beside a game and in the player's data.
const PACKS: &str = "packs";

/// Where packs of the exported game in `folder` are looked for: beside the
/// program, and in the folder with the player's `data`. That one is there for
/// good, while an update of the program replaces what is beside it.
pub(crate) fn places(folder: &Path, data: Option<&Path>) -> Vec<PathBuf> {
    // An app bundle of macOS has the game in `Contents/Resources`, and nothing
    // may be put into it.
    let above = match cfg!(target_os = "macos") && folder.ends_with("Contents/Resources/game") {
        true => folder.ancestors().nth(4),
        false => folder.parent(),
    };
    let places = above.into_iter().chain(data);
    places.map(|place| place.join(PACKS)).collect()
}

/// Copies the packs that lie beside the program, the first of the `places`, to
/// the last, which stays when an update replaces the program.
pub(crate) fn keep(places: &[PathBuf]) -> io::Result<()> {
    let [beside, .., data] = places else {
        return Ok(());
    };
    let Ok(entries) = fs::read_dir(beside) else {
        return Ok(());
    };
    for entry in entries {
        let folder = entry?.path();
        let (Some(name), Ok(pack)) = (folder.file_name(), fs::read(folder.join(PACK_FILE))) else {
            continue;
        };
        // Another version of it can be there under the same name.
        let mut to = data.join(name);
        let mut number = 2;
        let kept = loop {
            match fs::read(to.join(PACK_FILE)) {
                Ok(other) if other == pack => break true,
                Ok(_) => {
                    let mut name = name.to_owned();
                    name.push(format!("-{number}"));
                    to = data.join(name);
                    number += 1;
                }
                Err(_) => break false,
            }
        };
        if !kept {
            copy(&folder, &to)?;
            // This file makes the folder a pack: half of one is none.
            fs::write(to.join(PACK_FILE), pack)?;
        }
    }
    Ok(())
}

/// Copies what a pack has besides [`PACK_FILE`].
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let (path, to) = {
            let entry = entry?;
            (entry.path(), to.join(entry.file_name()))
        };
        if path.is_dir() {
            copy(&path, &to)?;
        } else if !path.ends_with(PACK_FILE) {
            fs::copy(&path, &to)?;
        }
    }
    Ok(())
}

/// Lays the packs in `places` over the game `bundle` with its `files`. Patches
/// come first, each on the version it is for, and then extra content, in the
/// order of the ids.
pub(crate) fn lay(
    bundle: &mut ProjectBundle,
    files: &mut GameFiles,
    places: &[PathBuf],
) -> Vec<PackState> {
    let manifest = bundle.files.get(MANIFEST_FILE);
    let manifest = manifest.and_then(|text| serde_json::from_str::<Manifest>(text).ok());
    let Some(manifest) = manifest else {
        return Vec::new();
    };
    let key = manifest.updates.public_key.as_deref();
    let key = key.and_then(|key| PublicKey::parse(key).ok());
    let mut states = Vec::new();
    let mut packs: Vec<Pack> = Vec::new();
    for (name, pack) in Pack::find(places, &manifest.id, key.as_ref()) {
        match pack {
            Ok(pack) => packs.push(pack),
            Err(error) => {
                log::warn!("the pack `{name}` is not used: {error}");
                states.push(PackState {
                    title: name.clone(),
                    id: name,
                    version: None,
                    problem: Some(refused(&error)),
                });
            }
        }
    }
    // Of each only the newest counts.
    packs.sort_by(|a, b| (&a.info.id, &b.info.version).cmp(&(&b.info.id, &a.info.version)));
    packs.dedup_by(|a, b| a.info.id == b.info.id);

    let mut version = manifest.version;
    let (mut patches, extra): (Vec<_>, Vec<_>) = packs
        .into_iter()
        .partition(|pack| pack.info.makes.is_some());
    // The one that goes furthest comes last.
    patches.sort_by(|a, b| a.info.makes.cmp(&b.info.makes));
    while let Some(next) = patches
        .iter()
        .rposition(|patch| is_newer(patch, &version) && patch.info.check_version(&version).is_ok())
    {
        let patch = patches.remove(next);
        let state = lay_one(bundle, files, &patch);
        if let (None, Some(makes)) = (&state.problem, &patch.info.makes) {
            version = makes.to_string();
        }
        states.push(state);
    }
    // What is left is for the version of another patch, or the game has it.
    let left = patches.iter().filter(|patch| is_newer(patch, &version));
    let left = left.filter_map(|patch| Some((patch, patch.info.check_version(&version).err()?)));
    states.extend(left.map(|(patch, error)| state(patch, Some(refused(&error)))));
    for pack in extra {
        states.push(match pack.info.check_version(&version) {
            Ok(()) => lay_one(bundle, files, &pack),
            Err(error) => state(&pack, Some(refused(&error))),
        });
    }
    states
}

fn is_newer(patch: &Pack, version: &str) -> bool {
    let version = Version::parse(version).ok();
    patch.info.makes.as_ref() > version.as_ref()
}

fn refused(error: &PackError) -> PackProblem {
    let kind = match error {
        PackError::Unsigned | PackError::Signature | PackError::NoKey => PackProblemKind::Stranger,
        PackError::OtherGame(_) => PackProblemKind::OtherGame,
        PackError::OtherVersion { .. } => PackProblemKind::OtherVersion,
        PackError::Format(_) => PackProblemKind::Newer,
        PackError::Unreadable(_) | PackError::Changed(_) | PackError::File { .. } => {
            PackProblemKind::Broken
        }
    };
    PackProblem {
        kind,
        message: error.to_string(),
    }
}

fn lay_one(bundle: &mut ProjectBundle, files: &mut GameFiles, pack: &Pack) -> PackState {
    let over = serde_json::from_str::<ProjectBundle>(pack.bundle());
    let problem = match over {
        Ok(over) if over.format == BUNDLE_FORMAT => {
            let has = over.assets.iter().cloned().collect();
            files.lay(Layer::pack(pack, has, over.stored.clone()));
            bundle.lay(over, &pack.info.removed);
            None
        }
        Ok(over) => Some(PackProblem {
            kind: PackProblemKind::Newer,
            message: format!("its bundle has format {}", over.format),
        }),
        Err(error) => Some(PackProblem {
            kind: PackProblemKind::Broken,
            message: error.to_string(),
        }),
    };
    state(pack, problem)
}

fn state(pack: &Pack, problem: Option<PackProblem>) -> PackState {
    if let Some(PackProblem { message, .. }) = &problem {
        log::warn!("the pack `{}` is not used: {message}", pack.info.id);
    }
    PackState {
        id: pack.info.id.clone(),
        title: pack.info.title.clone(),
        version: Some(pack.info.version.to_string()),
        problem,
    }
}
