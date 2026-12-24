//! Finding and reading the game a player runs.

use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(not(target_arch = "wasm32"))]
use kuroko_files::{GameFiles, Layer};
use kuroko_project::{
    AssetKind, BUNDLE_FORMAT, LoadError, Particles, Project, ProjectBundle, ProjectSource,
    TITLE_KEY, language_name,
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
    /// Its files; the host knows them when there are none.
    #[cfg(not(target_arch = "wasm32"))]
    pub files: Option<Arc<GameFiles>>,
    /// The assets whose files have another name than in the project.
    stored: BTreeMap<String, String>,
    /// The packs that were found.
    packs: Vec<PackState>,
    /// The folders they were looked for in.
    #[cfg(not(target_arch = "wasm32"))]
    pack_places: Vec<PathBuf>,
}

/// A pack beside the game, for the player to see.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackState {
    /// Its id, or its folder's name when it cannot be read.
    pub id: String,
    /// What it is called.
    pub title: String,
    /// Its version, when it can be read.
    pub version: Option<String>,
    /// Why it is not used.
    pub problem: Option<PackProblem>,
}

/// Why a pack is not used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackProblem {
    /// What a player has to know.
    pub kind: PackProblemKind,
    /// What its author has to.
    pub message: String,
}

/// What a player has to know about a pack that is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PackProblemKind {
    /// Nobody can tell that the game's author made it.
    Stranger,
    /// It is for another game.
    OtherGame,
    /// It is for another version of the game.
    OtherVersion,
    /// It is made for a newer player.
    Newer,
    /// A file is gone or damaged, or the game does not open with it.
    Broken,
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
    /// The words the game has for the menus in that language, by key.
    pub menu: BTreeMap<String, String>,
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
    /// The programs of its own transitions, by name.
    pub transitions: BTreeMap<String, String>,
    /// What falls and floats over its stage, by name.
    pub particles: BTreeMap<String, Particles>,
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
    /// Whether there is anything for the gallery: CGs, endings, music or scenes
    /// to read again.
    pub gallery: bool,
    /// Whether there is a map of the story.
    pub flowchart: bool,
    /// Whether there are words to look up.
    pub glossary: bool,
    /// Whether a menu gives the player only so much time.
    pub timed: bool,
    /// The packs beside the game, used or not.
    pub packs: Vec<PackState>,
    /// Whether players can look for newer versions of it.
    pub updates: bool,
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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CastInfo {
    /// The id.
    pub id: String,
    /// The name.
    pub name: String,
    /// The nameplate's color.
    pub color: String,
    /// Where a bubble points to on their sprite, from 0 at its left and top to 1.
    pub bubble: (f64, f64),
}

impl Game {
    /// Reads a game from the text of its bundle.
    pub fn from_bundle(text: &str) -> Result<Self, GameError> {
        let bundle: ProjectBundle = serde_json::from_str(text)?;
        if bundle.format != BUNDLE_FORMAT {
            return Err(GameError::Format(bundle.format));
        }
        Ok(Self {
            stored: bundle.stored.clone(),
            ..Self::from_source(&bundle)?
        })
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
            files: None,
            stored: BTreeMap::new(),
            packs: Vec::new(),
            #[cfg(not(target_arch = "wasm32"))]
            pack_places: Vec::new(),
        })
    }

    /// Reads the game in `folder`: an exported one or a project as its writer
    /// has it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_folder(folder: &Path) -> Result<Self, GameError> {
        Self::with_packs(folder, &[])
    }

    /// Reads the game in `folder` with the packs beside it and in the folder
    /// `data`, where the player's saves are.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open(folder: &Path, data: Option<&Path>) -> Result<Self, GameError> {
        Self::with_packs(folder, &crate::packs::places(folder, data))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn with_packs(folder: &Path, places: &[PathBuf]) -> Result<Self, GameError> {
        let unreadable = |message: String| GameError::Folder {
            folder: folder.display().to_string(),
            message,
        };
        let root = std::path::absolute(folder).map_err(|error| unreadable(error.to_string()))?;
        let file = folder.join(BUNDLE_FILE);
        if file.is_file() {
            let text = std::fs::read_to_string(file);
            let text = text.map_err(|error| unreadable(error.to_string()))?;
            let mut bundle: ProjectBundle = serde_json::from_str(&text)?;
            if bundle.format != BUNDLE_FORMAT {
                return Err(GameError::Format(bundle.format));
            }
            let ground = Layer::exported(root, bundle.stored.clone());
            let ground = ground.map_err(|error| unreadable(error.to_string()))?;
            let plain = (bundle.clone(), GameFiles::new(ground.clone()));
            let mut files = GameFiles::new(ground);
            let mut packs = crate::packs::lay(&mut bundle, &mut files, places);
            let mut game = Self::from_source(&bundle);
            if let (Err(error), true) = (&game, packs.iter().any(|pack| pack.problem.is_none())) {
                // Without them it can be played.
                let problem = PackProblem {
                    kind: PackProblemKind::Broken,
                    message: format!("the game does not open with it: {error}"),
                };
                log::warn!("no pack is used: {}", problem.message);
                for pack in packs.iter_mut().filter(|pack| pack.problem.is_none()) {
                    pack.problem = Some(problem.clone());
                }
                (bundle, files) = plain;
                game = Self::from_source(&bundle);
            }
            return Ok(Self {
                files: Some(Arc::new(files)),
                packs,
                pack_places: places.to_vec(),
                ..game?
            });
        }
        if !folder.join(kuroko_project::MANIFEST_FILE).is_file() {
            return Err(GameError::Missing(folder.display().to_string()));
        }
        let source = kuroko_project::DirSource::new(folder);
        let source = source.map_err(|error| unreadable(error.to_string()))?;
        Ok(Self::from_source(&source)?.in_folder(&root))
    }

    /// Copies the packs beside the program into the folder with the player's
    /// data. An update replaces the program with everything beside it.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn keep_packs(&self) -> impl FnOnce() -> std::io::Result<()> + Send + use<> {
        let places = self.pack_places.clone();
        move || crate::packs::keep(&places)
    }

    /// The game with its files in `folder`, for one that was read elsewhere.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn in_folder(self, folder: &Path) -> Self {
        Self {
            files: Some(Arc::new(GameFiles::new(Layer::folder(folder)))),
            ..self
        }
    }

    /// The address of the file `path`: where the player's own device has the
    /// game, its `file:` URL, with a `#` and a name after it when it is in an
    /// archive; else a part of an address, from the game's folder on.
    pub fn address(&self, path: &str) -> String {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(files) = &self.files {
            return files.address(path);
        }
        relative(self.stored.get(path).map_or(path, String::as_str))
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

    /// The words the game has for the menus in `language`, by key.
    pub fn menu_words(&self, language: &str) -> BTreeMap<String, String> {
        let translation = self.story.project().translation(language).into_iter();
        let words = translation.flat_map(kuroko_project::Translation::menu_words);
        words
            .map(|(key, text)| (key.to_owned(), text.to_owned()))
            .collect()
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
            bubble: card.bubble_point(),
        });
        GameInfo {
            id: manifest.id.clone(),
            title: manifest.title.clone(),
            version: manifest.version.clone(),
            locale: manifest.locales.default.clone(),
            language: manifest.locales.default.clone(),
            menu: self.menu_words(&manifest.locales.default),
            languages: languages.collect(),
            stage: StageInfo {
                width: manifest.stage.width,
                height: manifest.stage.height,
                fit_mode: manifest.stage.fit_mode,
            },
            theme: project.look(),
            fonts: fonts(project),
            effects: project.effect_programs(),
            transitions: project.transitions().clone(),
            particles: project.particles(),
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
                || !manifest.replays.is_empty()
                || self.music().next().is_some(),
            flowchart: manifest.flowchart.is_on(),
            glossary: !project.glossary.is_empty(),
            timed: self.story.timed(),
            packs: self.packs.clone(),
            updates: manifest.updates.has_source(),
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
}

/// `path` as a part of an address.
fn relative(path: &str) -> String {
    use std::fmt::Write as _;

    path.bytes().fold(String::new(), |mut address, byte| {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'.' | b'_' | b'~' => {
                address.push(char::from(byte));
            }
            _ => _ = write!(address, "%{byte:02X}"),
        }
        address
    })
}

/// The font files of a game, those its theme names first: the rest are for its
/// own screens, and for the other weights of a family.
fn fonts(project: &Project) -> Vec<String> {
    let look = project.look();
    let named = [look.font_family, look.title_font_family];
    let mut fonts: Vec<String> = named
        .into_iter()
        .chain(look.fonts.into_values())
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
