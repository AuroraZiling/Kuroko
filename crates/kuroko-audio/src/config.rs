//! The settings of the buses.

use std::collections::BTreeMap;

use kuroko_vm::{Preferences, VoicePreference};
use serde::{Deserialize, Serialize};

/// Volumes and voice behavior, from the player's settings and the game's.
///
/// Volumes are slider positions from 0 to 1. Loudness is heard on a curve, so a
/// slider at one half gives a quarter of the amplitude.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioBusConfig {
    /// Volume of everything.
    pub master: f64,
    /// Volume of the music.
    pub bgm: f64,
    /// Volume of the ambience.
    pub bgs: f64,
    /// Volume of the sound effects.
    pub se: f64,
    /// Volume of the voices.
    pub voice: f64,
    /// Volume of the interface's sounds.
    pub interface: f64,
    /// How much music and ambience drop while a voice plays, in decibels.
    pub ducking_db: f64,
    /// Whether advancing cuts the voice line off.
    pub interrupt_voice: bool,
    /// Settings of single characters' voices, by character id.
    pub characters: BTreeMap<String, VoicePreference>,
}

impl Default for AudioBusConfig {
    fn default() -> Self {
        Self {
            master: 1.0,
            bgm: 1.0,
            bgs: 1.0,
            se: 1.0,
            voice: 1.0,
            interface: 1.0,
            ducking_db: -6.0,
            interrupt_voice: true,
            characters: BTreeMap::new(),
        }
    }
}

impl AudioBusConfig {
    /// The player's settings over the game's: `ducking_db` and
    /// `interrupt_voice` are those of the manifest's `audio`.
    pub fn new(preferences: &Preferences, ducking_db: f64, interrupt_voice: bool) -> Self {
        Self {
            master: preferences.master_volume,
            bgm: preferences.bgm_volume,
            bgs: preferences.bgs_volume,
            se: preferences.se_volume,
            voice: preferences.voice_volume,
            interface: preferences.interface_volume,
            ducking_db,
            interrupt_voice: preferences.voice_interrupt.unwrap_or(interrupt_voice),
            characters: preferences.voices.clone(),
        }
    }

    /// The amplitude a character's voice setting gives.
    pub(crate) fn character(&self, id: Option<&str>) -> f64 {
        match id.and_then(|id| self.characters.get(id)) {
            Some(setting) if setting.muted => 0.0,
            Some(setting) => amplitude(setting.volume),
            None => 1.0,
        }
    }

    /// What ducking multiplies music and ambience by.
    pub(crate) fn duck(&self) -> f64 {
        10f64.powf(self.ducking_db.min(0.0) / 20.0)
    }
}

/// The amplitude of a slider position.
pub(crate) fn amplitude(slider: f64) -> f64 {
    let slider = slider.clamp(0.0, 1.0);
    slider * slider
}
