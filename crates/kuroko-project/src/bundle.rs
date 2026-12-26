//! A project in one JSON document, for the player.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    assets::{PROP_FOLDER, PROP_SUFFIX},
    collections::{DATA, RECORD_SUFFIX},
    directives::DIRECTIVES_FILE,
    glossary::GLOSSARY,
    keyframes::{ANIMATION_SUFFIX, ANIMATIONS},
    particles::{PARTICLE_FOLDER, PARTICLE_SUFFIX},
    project::{
        EFFECT_FOLDER, EFFECT_SUFFIX, EXTENSIONS_FILE, MANIFEST_FILE, SCENE_SUFFIX, THEME_FILE,
        TRANSITION_FOLDER,
    },
    source::{ProjectSource, SourceError},
    translation::TRANSLATIONS,
};

/// The version of the bundle's format.
pub const BUNDLE_FORMAT: u32 = 1;

/// The text files a player needs, and the names of the assets beside them.
/// It is a [`ProjectSource`], so the player loads it like a directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectBundle {
    /// [`BUNDLE_FORMAT`].
    pub format: u32,
    /// Text files by project-relative path.
    pub files: BTreeMap<String, String>,
    /// The asset files and TSX modules that exist, by project-relative path.
    pub assets: Vec<String>,
    /// The assets whose files have another name than in the project, as after
    /// a change of their format.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub stored: BTreeMap<String, String>,
}

/// Where a player reads text files, and how those are called.
const TEXTS: [(&str, &str); 11] = [
    (GLOSSARY, ".md"),
    (TRANSLATIONS, ".json"),
    (EFFECT_FOLDER, EFFECT_SUFFIX),
    (TRANSITION_FOLDER, EFFECT_SUFFIX),
    (PARTICLE_FOLDER, PARTICLE_SUFFIX),
    (PROP_FOLDER, PROP_SUFFIX),
    (ANIMATIONS, ANIMATION_SUFFIX),
    ("characters/", ".yaml"),
    ("scenes/", SCENE_SUFFIX),
    (DATA, RECORD_SUFFIX),
    // The components that `ui/extensions.json` names are among them.
    ("ui/", ".json"),
];

impl ProjectBundle {
    /// Bundles `source`. The lorebook stays out: it is for writers. So does what is
    /// not UTF-8 text, which [`Project::load`](crate::Project::load) reports.
    pub fn new(source: &dyn ProjectSource) -> Result<Self, SourceError> {
        let mut bundle = Self {
            format: BUNDLE_FORMAT,
            files: BTreeMap::new(),
            assets: Vec::new(),
            stored: BTreeMap::new(),
        };
        for path in source.files() {
            let own = [MANIFEST_FILE, THEME_FILE, EXTENSIONS_FILE, DIRECTIVES_FILE];
            let mut texts = TEXTS.iter();
            let text = own.contains(&path.as_str())
                || texts.any(|(folder, end)| path.starts_with(folder) && path.ends_with(end));
            if text {
                match source.read_text(&path) {
                    Ok(content) => _ = bundle.files.insert(path, content),
                    Err(SourceError::NotText { .. }) if path != MANIFEST_FILE => {}
                    Err(error) => return Err(error),
                }
            } else if path.starts_with("assets/") || path.starts_with("ui/") {
                bundle.assets.push(path);
            }
        }
        Ok(bundle)
    }

    /// The files that are others in it than in `base`, which
    /// [`lay`](Self::lay) turns into it, and the paths that are gone. Of its
    /// assets are those that `base` has not, too: whether one that both have is
    /// another one now is for the caller to see.
    ///
    /// A JSON file that both have becomes a merge patch (RFC 7386) with what
    /// changed in it: then two that change the same file, one after the other,
    /// both count.
    pub fn since(&self, base: &Self) -> (Self, Vec<String>) {
        let mut files = BTreeMap::new();
        for (path, text) in &self.files {
            let Some(old) = base.files.get(path) else {
                files.insert(path.clone(), text.clone());
                continue;
            };
            if old == text {
                continue;
            }
            let change = change(path, old, text).unwrap_or_else(|| Some(text.clone()));
            if let Some(change) = change {
                files.insert(path.clone(), change);
            }
        }
        let known = |all: &Vec<String>, path: &String| all.contains(path);
        let assets = self.assets.iter();
        let assets = assets.filter(|path| !known(&base.assets, path));
        let gone = (base.files.keys())
            .filter(|path| !self.files.contains_key(*path))
            .chain((base.assets.iter()).filter(|path| !known(&self.assets, path)));
        let removed = gone.cloned().collect();
        let over = Self {
            format: self.format,
            files,
            assets: assets.cloned().collect(),
            stored: BTreeMap::new(),
        };
        (over, removed)
    }

    /// Lays `over` on it, as [`since`](Self::since) makes one: files it has
    /// take the place of those by their name, and `removed` are gone. Where
    /// the assets are is not looked at: each of the two has its own.
    pub fn lay(&mut self, over: Self, removed: &[String]) {
        self.files.retain(|path, _| !removed.contains(path));
        for (path, text) in over.files {
            let old = self.files.get(&path);
            let text = old
                .and_then(|old| changed(&path, old, &text))
                .unwrap_or(text);
            self.files.insert(path, text);
        }
        self.assets.retain(|path| !removed.contains(path));
        self.assets.extend(over.assets);
        self.assets.sort();
        self.assets.dedup();
    }
}

fn objects(path: &str, one: &str, other: &str) -> Option<(Map<String, Value>, Map<String, Value>)> {
    let object = |text: &str| match serde_json::from_str(text) {
        Ok(Value::Object(object)) => Some(object),
        _ => None,
    };
    let json = path.ends_with(".json");
    json.then(|| Some((object(one)?, object(other)?)))?
}

/// The merge patch that turns the file `old` into `new`: `None` for a file
/// that has none, `Some(None)` when they say the same.
fn change(path: &str, old: &str, new: &str) -> Option<Option<String>> {
    let (old, new) = objects(path, old, new)?;
    let patch = merge_patch(&old, &new);
    Some((!patch.is_empty()).then(|| Value::Object(patch).to_string()))
}

fn merge_patch(old: &Map<String, Value>, new: &Map<String, Value>) -> Map<String, Value> {
    let gone = old.keys().filter(|key| !new.contains_key(*key));
    let mut patch: Map<_, _> = gone.map(|key| (key.clone(), Value::Null)).collect();
    for (key, new) in new {
        let change = match (old.get(key), new) {
            (Some(old), new) if old == new => continue,
            (Some(Value::Object(old)), Value::Object(new)) => Value::Object(merge_patch(old, new)),
            _ => new.clone(),
        };
        patch.insert(key.clone(), change);
    }
    patch
}

/// The file `old` with a merge patch.
fn changed(path: &str, old: &str, patch: &str) -> Option<String> {
    let (mut old, patch) = objects(path, old, patch)?;
    merge(&mut old, patch);
    Some(Value::Object(old).to_string())
}

fn merge(to: &mut Map<String, Value>, patch: Map<String, Value>) {
    for (key, new) in patch {
        match (to.get_mut(&key), new) {
            (_, Value::Null) => _ = to.remove(&key),
            (Some(Value::Object(old)), Value::Object(new)) => merge(old, new),
            (_, new) => _ = to.insert(key, new),
        }
    }
}

impl ProjectSource for ProjectBundle {
    fn files(&self) -> Vec<String> {
        self.files.keys().chain(&self.assets).cloned().collect()
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| SourceError::NotFound(path.to_owned()))
    }
}
