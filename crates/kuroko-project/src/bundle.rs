//! A project in one JSON document, for the player.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    project::{
        EFFECT_FOLDER, EFFECT_SUFFIX, EXTENSIONS_FILE, MANIFEST_FILE, SCENE_SUFFIX, THEME_FILE,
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
}

impl ProjectBundle {
    /// Bundles `source`. The lorebook stays out: it is for writers. So does what is
    /// not UTF-8 text, which [`Project::load`](crate::Project::load) reports.
    pub fn new(source: &dyn ProjectSource) -> Result<Self, SourceError> {
        let mut bundle = Self {
            format: BUNDLE_FORMAT,
            files: BTreeMap::new(),
            assets: Vec::new(),
        };
        for path in source.files() {
            let text = matches!(path.as_str(), MANIFEST_FILE | THEME_FILE | EXTENSIONS_FILE)
                || (path.starts_with(TRANSLATIONS) && path.ends_with(".json"))
                || (path.starts_with(EFFECT_FOLDER) && path.ends_with(EFFECT_SUFFIX))
                || (path.starts_with("characters/") && path.ends_with(".yaml"))
                || (path.starts_with("scenes/") && path.ends_with(SCENE_SUFFIX));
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
