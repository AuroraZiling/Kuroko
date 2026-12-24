//! What outlives every playthrough.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_project::{Manifest, VariableDecl};
use kuroko_script::Value;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::visits::Visits;

/// The profile of a player: it never rolls back and belongs to no save.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistentStore {
    /// `persistent.*` variables, without the prefix.
    pub vars: BTreeMap<String, Value>,
    /// Beats the player has read, as opaque keys.
    pub seen_beats: BTreeSet<String>,
    /// Keys of the CGs shown so far.
    pub unlocked_cgs: BTreeSet<String>,
    /// Keys of the music heard so far.
    pub heard_bgm: BTreeSet<String>,
    /// Ids of the endings reached.
    pub endings: BTreeSet<String>,
    /// Options the player has chosen before, as opaque keys.
    pub chosen: BTreeSet<String>,
    /// Keys of the glossary entries whose words the player has met.
    pub seen_terms: BTreeSet<String>,
    /// The scenes the gallery can play again, as opaque keys. Those read before
    /// the game had them are not here.
    pub replays: BTreeSet<String>,
    /// The player's settings.
    pub preferences: Preferences,
    /// How many passes of each [`Op::Set::once`](crate::compile::Op::Set) count
    /// already in the current playthrough. This does not go back with the player.
    #[serde(skip)]
    pub(crate) counted: BTreeMap<String, u32>,
    /// What it was like at the last visit to each label, in games with a map.
    /// It is kept by itself: it is larger than all the rest.
    #[serde(skip)]
    pub visits: Visits,
}

/// The player's settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    /// Characters the typewriter reveals per second; 0 shows text at once.
    pub text_speed: f64,
    /// How long auto-play lingers on a finished line, in milliseconds.
    pub auto_delay_ms: u32,
    /// Whether skipping goes on through text not read yet.
    pub skip_unread: bool,
    /// Volume of everything, from 0 to 1.
    pub master_volume: f64,
    /// Volume of the music.
    pub bgm_volume: f64,
    /// Volume of the ambience.
    pub bgs_volume: f64,
    /// Volume of the sound effects.
    pub se_volume: f64,
    /// Volume of the voices.
    pub voice_volume: f64,
    /// Whether advancing cuts the voice off; the manifest's choice when absent.
    pub voice_interrupt: Option<bool>,
    /// Settings of single characters' voices, by character id.
    pub voices: BTreeMap<String, VoicePreference>,
    /// The language the story is told in; the scripts' when absent, or when
    /// the game does not have it.
    pub language: Option<String>,
    /// A second language, shown under the first.
    pub subtitles: Option<String>,
    /// Whether the game saves by itself.
    pub autosave: bool,
    /// Whether skipping goes on once an option is chosen.
    pub skip_after_choice: bool,
    /// How large the story's text is, as a multiple of the size the theme has.
    pub text_scale: f64,
    /// The font the story is read in, one of the theme's `reader_fonts`; the
    /// theme's own when absent.
    pub font: Option<String>,
    /// How solid the dialogue box is, from 0 to 1, as a part of what the theme
    /// has.
    pub box_opacity: f64,
    /// Volume of the interface's sounds.
    pub interface_volume: f64,
    /// How much time there is for a choice that has a limit, as a multiple of
    /// what the script gives; 0 takes the limit away.
    pub choice_time: f64,
    /// The keys the player chose, by action; an empty one is none. Actions that
    /// are not here have the player's own.
    pub keys: BTreeMap<String, String>,
    /// The buttons of a controller the player chose, by action, as `keys`.
    pub buttons: BTreeMap<String, String>,
    /// How the player reads aloud by itself.
    pub self_voicing: SelfVoicing,
}

/// How a synthetic voice reads the game to those who do not see it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SelfVoicing {
    /// Whether it reads.
    pub on: bool,
    /// Which of the device's voices, by the device's name for it; the one the
    /// device takes for the language when absent, or when it is gone.
    pub voice: Option<String>,
    /// How fast it speaks, as a multiple of the usual.
    pub speed: f64,
}

impl Default for SelfVoicing {
    fn default() -> Self {
        Self {
            on: false,
            voice: None,
            speed: 1.0,
        }
    }
}

/// The setting of one character's voice.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VoicePreference {
    /// Volume, from 0 to 1.
    pub volume: f64,
    /// Whether the voice is off.
    pub muted: bool,
}

impl Default for VoicePreference {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            text_speed: 40.0,
            auto_delay_ms: 1200,
            skip_unread: false,
            master_volume: 1.0,
            bgm_volume: 0.7,
            bgs_volume: 0.7,
            se_volume: 0.8,
            voice_volume: 1.0,
            voice_interrupt: None,
            voices: BTreeMap::new(),
            language: None,
            subtitles: None,
            autosave: true,
            skip_after_choice: false,
            text_scale: 1.0,
            font: None,
            box_opacity: 1.0,
            interface_volume: 0.7,
            choice_time: 1.0,
            keys: BTreeMap::new(),
            buttons: BTreeMap::new(),
            self_voicing: SelfVoicing::default(),
        }
    }
}

impl Preferences {
    /// The settings in `stored` that can be read, and the default for others.
    fn salvaged(stored: &Json) -> Self {
        let mut kept = Self::default();
        let mut fields = serde_json::Map::new();
        for (key, value) in stored.as_object().into_iter().flatten() {
            fields.insert(key.clone(), value.clone());
            match serde_json::from_value(Json::Object(fields.clone())) {
                Ok(preferences) => kept = preferences,
                Err(_) => _ = fields.remove(key),
            }
        }
        kept
    }
}

impl PersistentStore {
    /// The store in `text`, as `serde_json` wrote it, and whether all of it could
    /// be read. Of a damaged one it is every part that still can.
    pub fn read(text: &str) -> (Self, bool) {
        if let Ok(whole) = serde_json::from_str(text) {
            return (whole, true);
        }
        let stored: Json = serde_json::from_str(text).unwrap_or_default();
        let names = |key: &str| {
            let names = stored[key].as_array().into_iter().flatten();
            names.filter_map(Json::as_str).map(str::to_owned).collect()
        };
        let vars = stored["vars"].as_object().into_iter().flatten();
        let vars = vars.filter_map(|(name, value)| {
            let value = serde_json::from_value(value.clone()).ok()?;
            Some((name.clone(), value))
        });
        let salvaged = Self {
            vars: vars.collect(),
            seen_beats: names("seen_beats"),
            unlocked_cgs: names("unlocked_cgs"),
            heard_bgm: names("heard_bgm"),
            endings: names("endings"),
            chosen: names("chosen"),
            seen_terms: names("seen_terms"),
            replays: names("replays"),
            preferences: Preferences::salvaged(&stored["preferences"]),
            counted: BTreeMap::new(),
            visits: Visits::default(),
        };
        (salvaged, false)
    }

    /// Gives every declared variable a value of its declared type, and forgets
    /// variables the game no longer has.
    pub(crate) fn conform(&mut self, manifest: &Manifest) {
        let restored = |(name, declared): (&String, &VariableDecl)| {
            let kept = self.vars.get(name).cloned();
            let value = kept.and_then(|value| value.coerce(declared.value_type));
            (
                name.clone(),
                value.unwrap_or_else(|| declared.default.clone()),
            )
        };
        self.vars = manifest.persistent_variables.iter().map(restored).collect();
    }

    /// A store with the same variables and settings and nothing else, for
    /// trying things out.
    pub(crate) fn scratch(&self) -> Self {
        Self {
            vars: self.vars.clone(),
            preferences: self.preferences.clone(),
            ..Self::default()
        }
    }
}
