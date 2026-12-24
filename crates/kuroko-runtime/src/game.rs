//! Finding and reading the game a player runs.

use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

use kuroko_project::{
    AssetKind, BUNDLE_FORMAT, LoadError, Project, ProjectBundle, ProjectSource, TITLE_KEY,
    language_name,
};
use kuroko_vm::{MusicPiece, Story};
use serde::Serialize;
use thiserror::Error;

/// The bundle inside a game's folder; the assets lie next to it.
pub const BUNDLE_FILE: &str = "game.json";
/// The environment variable naming the folder of the game to play.
pub const GAME_VARIABLE: &str = "KUROKO_GAME";

/// Why a game cannot be played.
#[derive(Debug, Error)]
pub enum GameError {
    /// The bundle is not one, or of another version.
    #[error("the game's bundle cannot be read: {0}")]
    Bundle(#[from] serde_json::Error),
    /// The bundle was made by another version of Kuroko.
    #[error("the game's bundle has format {0}; this player reads {BUNDLE_FORMAT}")]
    Format(u32),
    /// The project cannot be loaded.
    #[error(transparent)]
    Load(#[from] LoadError),
    /// The folder cannot be read.
    #[error("the game in `{folder}` cannot be read: {message}")]
    Folder {
        /// The folder.
        folder: String,
        /// The system's reason.
        message: String,
    },
    /// There is no game.
    #[error("there is no game here: `{0}` has neither `game.json` nor `kuroko.json`")]
    Missing(String),
}

/// A game ready to be played.
#[derive(Debug, Clone)]
pub struct Game {
    /// The story.
    pub story: Arc<Story>,
    /// The folder its assets lie in; the host knows it when there is none.
    #[cfg(not(target_arch = "wasm32"))]
    pub root: Option<PathBuf>,
}

/// What the player shows of a game before and around the story.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GameInfo {
    /// The game's id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its version.
    pub version: String,
    /// The language scripts are written in.
    pub locale: String,
    /// The language the story is told in.
    pub language: String,
    /// The languages it can be told in, the scripts' first.
    pub languages: Vec<LanguageInfo>,
    /// The logical stage.
    pub stage: StageInfo,
    /// The look.
    pub theme: kuroko_project::ResolvedTheme,
    /// The font files of the game, those its theme names first.
    pub fonts: Vec<String>,
    /// The programs of the game's own screen effects, by name.
    pub effects: BTreeMap<String, String>,
    /// The corner of the built-in HUD.
    pub hud: kuroko_project::HudPosition,
    /// Whether `ui/HudOverlay.tsx` takes the place of the built-in HUD.
    pub custom_hud: bool,
    /// Whether the game has TSX modules of its own.
    pub custom_ui: bool,
    /// The background of the title screen: `assets/bg/title.*`.
    pub title_image: Option<String>,
    /// The characters.
    pub cast: Vec<CastInfo>,
    /// Whether there are voice files.
    pub voiced: bool,
    /// Whether there is anything for the gallery: CGs, endings or music.
    pub gallery: bool,
    /// The `file:` URL of the folder with the assets, ending in a slash.
    /// `None` on the web, where they lie next to the page.
    pub root_url: Option<String>,
}

/// A language, as the settings list it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LanguageInfo {
    /// Its tag, such as `ja`.
    pub tag: String,
    /// What it calls itself.
    pub name: String,
}

/// The logical stage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct StageInfo {
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// How it fits a window of another shape.
    pub fit_mode: kuroko_project::FitMode,
}

/// A character, as the settings list them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CastInfo {
    /// The id.
    pub id: String,
    /// The name.
    pub name: String,
    /// The nameplate's color.
    pub color: String,
}

impl Game {
    /// Reads a game from the text of its bundle.
    pub fn from_bundle(text: &str) -> Result<Self, GameError> {
        let bundle: ProjectBundle = serde_json::from_str(text)?;
        if bundle.format != BUNDLE_FORMAT {
            return Err(GameError::Format(bundle.format));
        }
        Self::from_source(&bundle)
    }

    /// Reads a game from its project files. Problems in the project are
    /// logged and played around, as everywhere in Kuroko.
    pub fn from_source(source: &dyn ProjectSource) -> Result<Self, GameError> {
        let loaded = Project::load(source)?;
        for diagnostic in &loaded.diagnostics {
            log::warn!("{diagnostic}");
        }
        Ok(Self {
            story: Arc::new(Story::new(loaded.project)),
            #[cfg(not(target_arch = "wasm32"))]
            root: None,
        })
    }

    /// Reads the game in `folder`: an exported one or a project as its writer
    /// has it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_folder(folder: &Path) -> Result<Self, GameError> {
        let unreadable = |message: String| GameError::Folder {
            folder: folder.display().to_string(),
            message,
        };
        let bundle = folder.join(BUNDLE_FILE);
        let game = if bundle.is_file() {
            let text = std::fs::read_to_string(bundle);
            Self::from_bundle(&text.map_err(|error| unreadable(error.to_string()))?)?
        } else if folder.join(kuroko_project::MANIFEST_FILE).is_file() {
            let source = kuroko_project::DirSource::new(folder);
            Self::from_source(&source.map_err(|error| unreadable(error.to_string()))?)?
        } else {
            return Err(GameError::Missing(folder.display().to_string()));
        };
        let root = std::path::absolute(folder).map_err(|error| unreadable(error.to_string()))?;
        Ok(Self {
            root: Some(root),
            ..game
        })
    }

    /// The game with its files in `folder`, for one that was read elsewhere.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_folder(self, folder: &Path) -> Self {
        Self {
            root: Some(folder.to_owned()),
            ..self
        }
    }

    /// Where the game of this player is: the folder named by
    /// [`GAME_VARIABLE`], else `game` next to the program. A debug build
    /// without either, as `nsh run` and `nsh test` make, plays the starter
    /// game of its checkout.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn folder() -> PathBuf {
        if let Some(folder) = std::env::var_os(GAME_VARIABLE).filter(|folder| !folder.is_empty()) {
            return folder.into();
        }
        let program = std::env::current_exe().unwrap_or_default();
        let beside = program.parent().unwrap_or(Path::new("."));
        // In an app bundle of macOS, data lies in `Contents/Resources`.
        let resources = beside.join("../Resources/game");
        if resources.is_dir() {
            return resources;
        }
        let game = beside.join("game");
        if cfg!(debug_assertions) && !game.is_dir() {
            let starter =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/starter-game");
            if starter.is_dir() {
                return starter;
            }
        }
        game
    }

    /// What the player shows of the game, in the words of its scripts.
    pub fn info(&self) -> GameInfo {
        let project = self.story.project();
        let languages = project.languages().into_iter().map(|tag| LanguageInfo {
            tag: tag.to_owned(),
            name: match project.translation(tag) {
                Some(translation) => translation.own_name(),
                None => language_name(tag),
            },
        });
        let manifest = &project.manifest;
        let cast = project.cast.iter().map(|card| CastInfo {
            id: card.id.clone(),
            name: card.name.clone(),
            color: card.theme_color.clone(),
        });
        GameInfo {
            id: manifest.id.clone(),
            title: manifest.title.clone(),
            version: manifest.version.clone(),
            locale: manifest.locales.default.clone(),
            language: manifest.locales.default.clone(),
            languages: languages.collect(),
            stage: StageInfo {
                width: manifest.stage.width,
                height: manifest.stage.height,
                fit_mode: manifest.stage.fit_mode,
            },
            theme: project.look(),
            fonts: fonts(project),
            effects: project.effect_programs(),
            hud: project.theme.hud.position,
            custom_hud: project.has_custom_hud(),
            custom_ui: project.has_custom_ui(),
            title_image: self.title_asset(AssetKind::Bg),
            cast: cast.collect(),
            voiced: project
                .asset_files()
                .any(|path| path.starts_with("assets/audio/voice/")),
            gallery: !self.story.gallery().is_empty()
                || !self.story.endings().is_empty()
                || self.music().next().is_some(),
            root_url: self.root_url(),
        }
    }

    /// The music for the music room: the title screen's, then the story's, each
    /// in its place.
    pub(crate) fn music(&self) -> impl Iterator<Item = MusicPiece> {
        let title = self.title_asset(AssetKind::Bgm).map(|path| MusicPiece {
            key: TITLE_KEY.to_owned(),
            path: Some(path),
            loop_start: None,
            loop_end: None,
        });
        let told = &self.story.project().manifest.music;
        let story = self.story.music().iter().cloned();
        let mut pieces: Vec<_> = title
            .into_iter()
            .chain(story.filter(|piece| piece.key != TITLE_KEY))
            .filter(|piece| told.get(&piece.key).is_none_or(|told| !told.hidden))
            .collect();
        let place = |piece: &MusicPiece| told.get(&piece.key).and_then(|told| told.order);
        // Those without a place come last, as they are.
        pieces.sort_by_key(|piece| (place(piece).is_none(), place(piece)));
        pieces.into_iter()
    }

    /// The file of the title screen's background or music.
    pub(crate) fn title_asset(&self, kind: AssetKind) -> Option<String> {
        let project = self.story.project();
        project.asset(kind, TITLE_KEY).map(str::to_owned)
    }

    #[cfg(target_arch = "wasm32")]
    fn root_url(&self) -> Option<String> {
        None
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn root_url(&self) -> Option<String> {
        self.root.as_deref().map(file_url)
    }
}

/// The font files of a game, those its theme names first: the rest are for its
/// own screens, and for the other weights of a family.
fn fonts(project: &Project) -> Vec<String> {
    let look = project.look();
    let named = [look.font_family, look.title_font_family];
    let mut fonts: Vec<String> = named
        .into_iter()
        .chain(look.reader_fonts)
        .filter(|family| project.asset(AssetKind::Font, family).is_some())
        .collect();
    let folder = AssetKind::Font.directories()[0];
    let known = AssetKind::Font.extensions();
    fonts.extend(project.asset_files().filter_map(|file| {
        let (_, extension) = file.strip_prefix(folder)?.rsplit_once('.')?;
        known.contains(&extension).then(|| file.to_owned())
    }));
    let mut seen = BTreeSet::new();
    fonts.retain(|file| seen.insert(file.clone()));
    fonts
}

/// The `file:` URL of a directory.
#[cfg(not(target_arch = "wasm32"))]
fn file_url(directory: &Path) -> String {
    use std::fmt::Write;

    let path = directory.to_string_lossy().replace('\\', "/");
    let mut url = String::from("file://");
    if !path.starts_with('/') {
        url.push('/');
    }
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'.' | b'_' | b'~' => {
                url.push(char::from(byte));
            }
            _ => _ = write!(url, "%{byte:02X}"),
        }
    }
    if !url.ends_with('/') {
        url.push('/');
    }
    url
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn folders_become_urls() {
        let url = |path: &str| file_url(Path::new(path));
        assert_eq!(url("/home/ai/my game"), "file:///home/ai/my%20game/");
        assert_eq!(
            url("D:\\Games\\黒子"),
            "file:///D:/Games/%E9%BB%92%E5%AD%90/"
        );
    }
}
