//! What is kept on the device: the profile and the saves of a game.

use kuroko_vm::{SaveSlot, StageSnapshot};
use serde::{Deserialize, Serialize};

/// A save as it is stored: the VM's, and the stage for its picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSave {
    /// The VM's save.
    pub save: SaveSlot,
    /// The settled stage when it was made, a [`StageSnapshot`]. Only the
    /// picture of the slot needs it, so another version's may be anything.
    pub stage: serde_json::Value,
}

/// A slot of the save and load screens.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SaveInfo {
    /// The slot's name.
    pub slot: String,
    /// When it was made, in milliseconds since 1970.
    pub timestamp_ms: u64,
    /// The scene's title.
    pub scene_title: String,
    /// The label's title.
    pub label_title: Option<String>,
    /// The beginning of the line it was made at.
    pub summary: String,
    /// The stage, for the slot's picture.
    pub stage: serde_json::Value,
}

impl StoredSave {
    pub(crate) fn new(save: SaveSlot, stage: &StageSnapshot) -> Self {
        Self {
            save,
            stage: serde_json::to_value(stage).unwrap_or_default(),
        }
    }

    pub(crate) fn info(self, slot: &str) -> SaveInfo {
        let save = self.save;
        SaveInfo {
            slot: slot.to_owned(),
            timestamp_ms: save.timestamp_ms,
            scene_title: save.scene_title,
            label_title: save.label_title,
            summary: save.summary,
            stage: self.stage,
        }
    }
}

/// The storage keys of a game. Every key starts with the game's id, because a
/// player that opens several games keeps them in one storage.
#[derive(Debug, Clone)]
pub(crate) struct Keys {
    game: String,
}

impl Keys {
    pub(crate) fn new(game: &str) -> Self {
        Self {
            game: game.to_owned(),
        }
    }

    pub(crate) fn profile(&self) -> String {
        format!("{}:profile", self.game)
    }

    /// Where a profile that is damaged is put away.
    pub(crate) fn damaged_profile(&self) -> String {
        format!("{}:profile:damaged", self.game)
    }

    pub(crate) fn save(&self, slot: &str) -> String {
        format!("{}:save:{slot}", self.game)
    }

    /// The slot a key belongs to.
    pub(crate) fn slot<'a>(&self, key: &'a str) -> Option<&'a str> {
        key.strip_prefix(self.game.as_str())?.strip_prefix(":save:")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_tell_games_apart() {
        let keys = Keys::new("com.example.a");
        assert_eq!(keys.slot(&keys.save("3")), Some("3"));
        assert_eq!(keys.slot(&keys.profile()), None);
        assert_eq!(keys.slot(&keys.damaged_profile()), None);
        assert_eq!(keys.slot(&Keys::new("com.example.ab").save("3")), None);
    }
}
