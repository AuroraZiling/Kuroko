//! `kuroko.json`.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_script::{Code, Diagnostic, Value, ValueType, expr::ExprKind};
use serde::{Deserialize, Serialize};

use crate::{
    assets::AssetKind,
    data::DataFile,
    revisit::{Flowchart, Replay},
    shipping::{ExportSettings, UpdateSettings},
};

/// The manifest schema this version reads.
pub const SCHEMA_VERSION: u32 = 1;
/// What scripts write before a persistent variable's name.
pub const PERSISTENT_PREFIX: &str = "persistent.";
/// What scripts write before the name of a value that lives until the called
/// label returns.
pub const LOCAL_PREFIX: &str = "local.";
/// The key of the background and the music of the title screen.
pub const TITLE_KEY: &str = "title";

/// The project manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The JSON Schema editors validate against.
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// [`SCHEMA_VERSION`].
    pub schema_version: u32,
    /// Reverse-DNS id of the game, which also names its save storage.
    pub id: String,
    /// The game's title.
    pub title: String,
    /// The game's version.
    pub version: String,
    /// The picture of the game's program: a square one in `assets/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// The scene the story starts in.
    pub entry_scene: String,
    /// The label the story starts at.
    #[serde(default = "default_entry_label")]
    pub entry_label: String,
    /// The logical stage.
    #[serde(default)]
    pub stage: StageSettings,
    /// Audio defaults.
    #[serde(default)]
    pub audio: AudioSettings,
    /// Story variables, which rollback and saves restore.
    #[serde(default)]
    pub variables: BTreeMap<String, VariableDecl>,
    /// Variables kept across playthroughs, read and set as `persistent.<name>`.
    #[serde(default)]
    pub persistent_variables: BTreeMap<String, VariableDecl>,
    /// Languages.
    #[serde(default)]
    pub locales: Locales,
    /// How the gallery shows its pictures.
    #[serde(default, skip_serializing_if = "GallerySettings::is_empty")]
    pub gallery: GallerySettings,
    /// What the music room says about the music, by the keys scripts use.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub music: BTreeMap<String, MusicInfo>,
    /// The map of the story in the menu.
    #[serde(default, skip_serializing_if = "Flowchart::is_default")]
    pub flowchart: Flowchart,
    /// The scenes the gallery plays again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub replays: Vec<Replay>,
    /// What an export makes of the game's files.
    #[serde(default, skip_serializing_if = "ExportSettings::is_empty")]
    pub export: ExportSettings,
    /// Where newer versions of the game come from.
    #[serde(default, skip_serializing_if = "UpdateSettings::is_empty")]
    pub updates: UpdateSettings,
}

/// How the gallery shows its pictures.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct GallerySettings {
    /// Pictures that belong together. One that is in no group stands alone.
    pub groups: Vec<CgGroup>,
}

impl GallerySettings {
    fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }
}

/// Pictures that share a place in the gallery, such as the variants of one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CgGroup {
    /// What the gallery calls them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The keys `@cg` uses, in the order they are looked at.
    pub cgs: Vec<String>,
}

/// What the music room says about a piece of music.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct MusicInfo {
    /// Its title; the key without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Who made it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composer: Option<String>,
    /// Its place in the list: smaller numbers come first, and pieces without
    /// one after them, in the order of the scripts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,
    /// Whether the music room leaves it out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

/// Whether `file` is where the game's pictures are, and one by its name.
pub(crate) fn is_picture(file: &str) -> bool {
    let extension = file.rsplit_once('.').map(|(_, extension)| extension);
    file.starts_with("assets/")
        && extension.is_some_and(|format| AssetKind::Ui.extensions().contains(&format))
}

fn default_entry_label() -> String {
    kuroko_script::IMPLICIT_LABEL.to_owned()
}

/// The logical stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct StageSettings {
    /// Logical width.
    pub width: u32,
    /// Logical height.
    pub height: u32,
    /// How the stage fits a window of another aspect ratio.
    pub fit_mode: FitMode,
    /// Whether characters shown without `at` are spread evenly.
    pub auto_formation: bool,
    /// Whether the speaker is emphasized and the others dimmed.
    pub auto_speaker_focus: bool,
    /// Brightness of characters who are not speaking, from 0 to 1.
    pub dim_non_speaker_brightness: f64,
}

impl Default for StageSettings {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fit_mode: FitMode::Letterbox,
            auto_formation: true,
            auto_speaker_focus: true,
            dim_non_speaker_brightness: 0.72,
        }
    }
}

/// How the stage fits a window of another aspect ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitMode {
    /// The whole stage, with bars around it.
    Letterbox,
    /// The background bleeds to the edges; characters stay in the safe area.
    CoverSafe,
}

/// Audio defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct AudioSettings {
    /// How much music and ambience drop while a voice plays, in decibels.
    pub voice_ducking_db: f64,
    /// Whether advancing cuts the voice line off.
    pub voice_interrupt_on_advance: bool,
    /// Whether a line without a voice plays the file named after it, where
    /// there is one: `assets/audio/voice/<scene>/<beat id>`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_voice: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            voice_ducking_db: -6.0,
            voice_interrupt_on_advance: true,
            auto_voice: false,
        }
    }
}

/// A variable's type and initial value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VariableDecl {
    /// The type assignments are checked against.
    #[serde(rename = "type")]
    pub value_type: ValueType,
    /// The value a new game starts with.
    pub default: Value,
}

/// The game's languages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Locales {
    /// The language scripts are written in.
    pub default: String,
    /// Every language the game offers.
    #[serde(default)]
    pub supported: Vec<String>,
}

impl Default for Locales {
    fn default() -> Self {
        Self {
            default: "en".to_owned(),
            supported: vec!["en".to_owned()],
        }
    }
}

impl Manifest {
    /// The declared type of `path` as scripts write it, `persistent.` included.
    pub fn variable_type(&self, path: &str) -> Option<ValueType> {
        let declared = match path.strip_prefix(PERSISTENT_PREFIX) {
            Some(name) => self.persistent_variables.get(name),
            None => self.variables.get(path),
        };
        declared.map(|declared| declared.value_type)
    }

    /// Every variable path as scripts write it.
    pub fn variable_paths(&self) -> impl Iterator<Item = String> + '_ {
        let persistent = self
            .persistent_variables
            .keys()
            .map(|name| format!("{PERSISTENT_PREFIX}{name}"));
        self.variables.keys().cloned().chain(persistent)
    }

    /// Checks what the types cannot say, and gives defaults their declared type.
    pub(crate) fn validate(&mut self, file: &DataFile, diagnostics: &mut Vec<Diagnostic>) {
        let mut report = |code: Code, key: &str, message: String| {
            diagnostics.push(file.at_key(code, key, message));
        };
        if self.schema_version != SCHEMA_VERSION {
            let found = self.schema_version;
            let message = format!(
                "schema version {found} is not supported; this is version {SCHEMA_VERSION}"
            );
            report(Code::Syntax, "schema_version", message);
        }
        let id_ok = self.id.contains('.')
            && self.id.split('.').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            });
        if !id_ok {
            let message = format!(
                "`{}` is not a reverse-DNS id like `com.example.game`",
                self.id
            );
            report(Code::Syntax, "id", message);
        }
        if let Some(icon) = &self.icon
            && !is_picture(icon)
        {
            let message = format!("`{icon}` is not a picture in `assets/`");
            report(Code::Syntax, "icon", message);
        }
        let stage = &self.stage;
        if !(64..=16384).contains(&stage.width) || !(64..=16384).contains(&stage.height) {
            let message = "the stage is between 64 and 16384 on each side".to_owned();
            report(Code::Syntax, "stage", message);
        }
        if !(0.0..=1.0).contains(&stage.dim_non_speaker_brightness) {
            let message = "`dim_non_speaker_brightness` is between 0 and 1".to_owned();
            report(Code::Syntax, "dim_non_speaker_brightness", message);
        }
        if !(-60.0..=0.0).contains(&self.audio.voice_ducking_db) {
            let message = "`voice_ducking_db` is between -60 and 0".to_owned();
            report(Code::Syntax, "voice_ducking_db", message);
        }
        self.export.validate(file, diagnostics);
        self.updates.validate(&self.version, file, diagnostics);
        let mut report = |code: Code, key: &str, message: String| {
            diagnostics.push(file.at_key(code, key, message));
        };
        let mut grouped = BTreeSet::new();
        for group in &self.gallery.groups {
            if group.cgs.is_empty() {
                let message = "a group of the gallery has at least one picture".to_owned();
                report(Code::Syntax, "gallery", message);
            }
            for key in &group.cgs {
                if !grouped.insert(key) {
                    let message = format!("the picture `{key}` is in the gallery twice");
                    report(Code::Syntax, key, message);
                }
            }
        }
        for replay in &mut self.replays {
            for (name, value) in &mut replay.variables {
                let Some(declared) = self.variables.get(name) else {
                    let message = format!("the story has no variable `{name}`");
                    report(Code::Variable, name, message);
                    continue;
                };
                let (declared, found) = (declared.value_type, value.value_type());
                match value.clone().coerce(declared) {
                    Some(fitting) => *value = fitting,
                    None => {
                        let message =
                            format!("`{name}` is declared {declared}, but this is {found}");
                        report(Code::Variable, name, message);
                    }
                }
            }
        }
        for (name, declared) in self
            .variables
            .iter_mut()
            .chain(&mut self.persistent_variables)
        {
            let valid = matches!(
                kuroko_script::parse_expr(name, 0).map(|expr| expr.kind),
                Ok(ExprKind::Var(path)) if path == *name
            );
            if name.starts_with(PERSISTENT_PREFIX) {
                let message = format!(
                    "declare `{name}` under `persistent_variables`, without `{PERSISTENT_PREFIX}`"
                );
                report(Code::Syntax, name, message);
            } else if name == "local" || name.starts_with(LOCAL_PREFIX) {
                let message = format!(
                    "`{LOCAL_PREFIX}` is for what `@local` and the arguments of a `@call` set: \
                     give `{name}` another name"
                );
                report(Code::Syntax, name, message);
            } else if !valid {
                report(
                    Code::Syntax,
                    name,
                    format!("`{name}` is not a valid variable name"),
                );
            }
            let (declared_type, found) = (declared.value_type, declared.default.value_type());
            match declared.default.clone().coerce(declared_type) {
                Some(value) => declared.default = value,
                None => {
                    let message =
                        format!("`{name}` is declared {declared_type}, but its default is {found}");
                    report(Code::Variable, name, message);
                }
            }
        }
    }
}
