//! The stage as the story knows it.

use std::collections::BTreeMap;

use kuroko_project::Tint;
use kuroko_script::ast::{DialogueMode, Placement, Tone};
use serde::{Deserialize, Serialize};

use crate::view::{PageLine, VoiceView};

/// Everything on stage. It rolls back and is saved with the variables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StageState {
    /// The background.
    pub background: Option<ImageState>,
    /// The CG over the background. It hides the characters who were on stage
    /// when it opened, until the next `@bg` closes it.
    pub cg: Option<ImageState>,
    /// The looping video over the background.
    pub video: Option<VideoState>,
    /// The characters, in the order they came on.
    pub characters: Vec<CharacterState>,
    /// What characters wear, by id: it stays on while they are away.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub outfits: BTreeMap<String, String>,
    /// The props, in the order they came on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<PropState>,
    /// The character whose line it is.
    pub focus: Option<String>,
    /// The camera.
    pub camera: Camera,
    /// The animation that repeats on the camera.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub camera_animation: Option<String>,
    /// Lasting screen effects and their intensity, by name.
    pub effects: BTreeMap<String, f64>,
    /// Whether the HUD is shown.
    pub hud: bool,
    /// The music.
    pub bgm: Option<Bgm>,
    /// The ambient loops, by name.
    pub bgs: BTreeMap<String, Bgs>,
    /// The sound effects that repeat, by key.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub se: BTreeMap<String, SeLoop>,
    /// How dialogue is shown.
    pub mode: DialogueMode,
    /// Whose phone a `chat` is on, as the script names them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
    /// The lines of the current full-screen page, or of the conversation.
    pub page: Vec<PageLine>,
    /// The last line shown, which a choice menu answers.
    pub last_line: Option<PageLine>,
    /// The voice clip started since the last line, which belongs to the next one.
    pub voice: Option<VoiceView>,
}

impl Default for StageState {
    fn default() -> Self {
        Self {
            background: None,
            cg: None,
            video: None,
            characters: Vec::new(),
            outfits: BTreeMap::new(),
            props: Vec::new(),
            focus: None,
            camera: Camera::default(),
            camera_animation: None,
            effects: BTreeMap::new(),
            hud: true,
            bgm: None,
            bgs: BTreeMap::new(),
            se: BTreeMap::new(),
            mode: DialogueMode::Adv,
            own: None,
            page: Vec::new(),
            last_line: None,
            voice: None,
        }
    }
}

/// A background or CG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageState {
    /// The key scripts use.
    pub key: String,
    /// What it should show, for the placeholder.
    pub description: Option<String>,
}

/// A looping video.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoState {
    /// The key scripts use.
    pub key: String,
}

/// How a character or a prop is drawn, beyond its picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookState {
    /// How far it is turned about its anchor, in degrees; clockwise is positive.
    #[serde(skip_serializing_if = "is_zero")]
    pub rotate: f64,
    /// From 0 to 1.
    #[serde(skip_serializing_if = "is_one")]
    pub opacity: f64,
    /// What its colors are multiplied by.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<Tint>,
    /// How it lies over what is behind it.
    #[serde(skip_serializing_if = "Blend::is_normal")]
    pub blend: Blend,
    /// The animation that repeats on it. One that plays once leaves only
    /// where it ends.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
    /// Lasting effects on it alone, and their intensity, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub effects: BTreeMap<String, f64>,
}

impl Default for LookState {
    fn default() -> Self {
        Self {
            rotate: 0.0,
            opacity: 1.0,
            tint: None,
            blend: Blend::Normal,
            animation: None,
            effects: BTreeMap::new(),
        }
    }
}

impl LookState {
    /// Whether it is just the picture.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

pub(crate) fn is_zero(number: &f64) -> bool {
    *number == 0.0
}

pub(crate) fn is_one(number: &f64) -> bool {
    *number == 1.0
}

pub(crate) fn one() -> f64 {
    1.0
}

/// How a picture lies over what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Blend {
    /// It covers it.
    #[default]
    Normal,
    /// Its light is added: fire, glows.
    Add,
    /// It darkens it, as a shadow does.
    Multiply,
    /// It lightens it, more softly than `add`: smoke, mist.
    Screen,
}

impl Blend {
    /// The one scripts call `name`.
    pub fn named(name: &str) -> Self {
        match name {
            "add" => Blend::Add,
            "multiply" => Blend::Multiply,
            "screen" => Blend::Screen,
            _ => Blend::Normal,
        }
    }

    /// Whether it is as every picture is.
    pub fn is_normal(&self) -> bool {
        *self == Blend::Normal
    }
}

/// A character on stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterState {
    /// The character's id.
    pub id: String,
    /// The expression shown.
    pub expression: String,
    /// How they stand; `None` is the first pose of their card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<String>,
    /// The position given by the script; `None` leaves it to the formation.
    pub at: Option<Placement>,
    /// A factor on the character's default scale.
    pub scale: f64,
    /// Whether the sprite is mirrored.
    pub flip: bool,
    /// Drawing order; higher is nearer.
    pub z: i32,
    /// Whether the current CG hides the character.
    pub behind_cg: bool,
    /// How they are drawn, beyond their picture.
    #[serde(default, skip_serializing_if = "LookState::is_plain")]
    pub look: LookState,
}

/// A thing on stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PropState {
    /// The key scripts use.
    pub key: String,
    /// What it should show, for the placeholder.
    pub description: Option<String>,
    /// Where its middle is.
    pub at: Placement,
    /// Its height, against the stage's.
    pub size: f64,
    /// Whether it is mirrored.
    pub flip: bool,
    /// Drawing order among the characters; at the same height it is nearer.
    pub z: i32,
    /// Whether the current CG hides it.
    pub behind_cg: bool,
    /// How it is drawn, beyond its picture.
    #[serde(default, skip_serializing_if = "LookState::is_plain")]
    pub look: LookState,
}

/// The camera.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Camera {
    /// The magnification.
    pub zoom: f64,
    /// Horizontal offset of the view, as a fraction of the stage's width.
    pub x: f64,
    /// Vertical offset of the view, as a fraction of the stage's height.
    pub y: f64,
    /// How far it leans to the right, in degrees: what it sees leans to the
    /// left. It goes as near as it must for no corner to be empty.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub roll: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            x: 0.0,
            y: 0.0,
            roll: 0.0,
        }
    }
}

/// Playing music.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bgm {
    /// The key scripts use.
    pub key: String,
    /// The file.
    pub path: Option<String>,
    /// From 0 to 1.
    pub volume: f64,
    /// Where the loop starts, in seconds. With a `next` it is that one's.
    pub loop_start: Option<f64>,
    /// Where the loop ends, in seconds.
    pub loop_end: Option<f64>,
    /// Where it comes from, and how dull it is.
    #[serde(default, skip_serializing_if = "Tone::is_plain")]
    pub tone: Tone,
    /// The music that follows at its end. Then it does not repeat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<NextBgm>,
}

/// The music that follows another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextBgm {
    /// The key scripts use.
    pub key: String,
    /// The file.
    pub path: Option<String>,
}

/// A sound effect that repeats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeLoop {
    /// The file.
    pub path: Option<String>,
    /// From 0 to 1.
    pub volume: f64,
    /// The playback rate.
    pub rate: f64,
    /// Where it comes from, and how dull it is.
    #[serde(default, skip_serializing_if = "Tone::is_plain")]
    pub tone: Tone,
}

/// A playing ambient loop.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bgs {
    /// The key scripts use.
    pub key: String,
    /// The file.
    pub path: Option<String>,
    /// From 0 to 1.
    pub volume: f64,
    /// Where it comes from, and how dull it is.
    #[serde(default, skip_serializing_if = "Tone::is_plain")]
    pub tone: Tone,
}
