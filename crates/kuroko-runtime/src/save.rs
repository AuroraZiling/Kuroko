//! What is kept on the device: the profile and the saves of a game.

use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD};
use kuroko_vm::{SAVE_FORMAT, SaveSlot, StageSnapshot};
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What a save that is packed begins with; one that is not begins with `{`.
const PACKED: &str = "zlib:";
/// How hard packing tries, out of 10.
const EFFORT: u8 = 6;
/// The largest text a packed save may hold: far more than a device keeps.
const LARGEST: usize = 64 * 1024 * 1024;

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

    /// The save as the device keeps it. A game has 5 MiB for everything, and a
    /// save says much many times over: each beat to go back to has all of the
    /// variables. So those have only what is different, and all of it is packed.
    pub fn write(&self) -> serde_json::Result<String> {
        let mut stored = serde_json::to_value(self)?;
        let (vars, history) = variables(&mut stored);
        for earlier in history {
            earlier.retain(|name, value| vars.get(name) != Some(value));
        }
        let packed = compress_to_vec_zlib(&serde_json::to_vec(&stored)?, EFFORT);
        Ok(format!("{PACKED}{}", STANDARD_NO_PAD.encode(packed)))
    }

    /// Reads what [`write`](Self::write) made, or the JSON alone. The error is
    /// for the player.
    pub fn read(text: &str) -> Result<Self, String> {
        let damaged = |error: &dyn std::fmt::Display| format!("the save is damaged: {error}");
        let mut stored: Value = match text.strip_prefix(PACKED) {
            None => serde_json::from_str(text),
            Some(packed) => {
                let packed = STANDARD_NO_PAD.decode(packed);
                let packed = packed.map_err(|error| damaged(&error))?;
                let text = decompress_to_vec_zlib_with_limit(&packed, LARGEST);
                serde_json::from_slice(&text.map_err(|error| damaged(&error))?)
            }
        }
        .map_err(|error| damaged(&error))?;
        // The format is compared before the rest, so that a newer save is refused
        // for its version and not for a field.
        let format = stored["save"]["format"].as_u64().unwrap_or_default();
        if format > u64::from(SAVE_FORMAT) {
            return Err("the save was made by a newer version of the engine".to_owned());
        }
        let (vars, history) = variables(&mut stored);
        for earlier in history {
            for (name, value) in &vars {
                if !earlier.contains_key(name) {
                    earlier.insert(name.clone(), value.clone());
                }
            }
        }
        serde_json::from_value(stored).map_err(|error| damaged(&error))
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

/// The variables of a stored save, and those of each beat before it. All of them
/// are the ones the game declares, so what one lacks is as in the save.
fn variables(
    stored: &mut Value,
) -> (
    Map<String, Value>,
    impl Iterator<Item = &mut Map<String, Value>>,
) {
    let vars = stored["save"]["beat"]["vars"].as_object().cloned();
    let history = stored.pointer_mut("/save/history");
    let history = history.and_then(Value::as_array_mut).into_iter().flatten();
    let history = history.filter_map(|beat| beat.get_mut("vars")?.as_object_mut());
    (vars.unwrap_or_default(), history)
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
    use std::sync::Arc;

    use kuroko_project::{MemorySource, Project};
    use kuroko_vm::{PersistentStore, Story, Vm};
    use nsh_core::storage::QUOTA;
    use serde_json::json;

    use super::*;

    /// A save in the middle of a game with this many variables, each with a value
    /// of its own.
    fn save(variables: usize) -> StoredSave {
        let mut random = 7_u64;
        let mut variable = |number: usize| {
            random = random
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1);
            let declared = match number % 3 {
                0 => json!({ "type": "int", "default": random >> 52 }),
                1 => json!({ "type": "bool", "default": random >> 63 == 1 }),
                _ => json!({ "type": "string", "default": format!("{:x}", random >> 24) }),
            };
            (format!("chapter.variable_{number}"), declared)
        };
        let variables: serde_json::Map<_, _> = (0..variables).map(&mut variable).collect();
        let manifest = json!({
            "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
            "variables": variables,
        });
        let lines = (0..60).map(|n| format!("@set chapter.variable_0 += {n}\nLine {n}.\n\n"));
        let source = MemorySource::new()
            .with("kuroko.json", manifest.to_string())
            .with(
                "scenes/a.scene.md",
                format!("## start\n{}", lines.collect::<String>()),
            );
        let story = Story::new(Project::load(&source).expect("a game").project);
        let mut vm = Vm::new(Arc::new(story), PersistentStore::default());
        vm.start().expect("it starts");
        for _ in 0..50 {
            vm.step_advance().expect("it goes on");
        }
        let slot = vm.save(kuroko_vm::SaveInfo::default()).expect("a save");
        StoredSave::new(slot, &vm.snapshot())
    }

    #[test]
    fn every_slot_of_a_large_game_fits() {
        // Eight pages of six slots, and the quick one.
        const SLOTS: usize = 49;
        let save = save(3000);
        let plain = serde_json::to_string(&save).expect("JSON");
        assert!(plain.len() * SLOTS > QUOTA, "{} bytes", plain.len());
        let packed = save.write().expect("packed");
        assert!(packed.len() * SLOTS < QUOTA / 2, "{} bytes", packed.len());
        assert_eq!(StoredSave::read(&packed).as_ref(), Ok(&save));
        // Earlier saves are not packed.
        assert_eq!(StoredSave::read(&plain).as_ref(), Ok(&save));
    }

    #[test]
    fn a_save_that_cannot_be_read_says_why() {
        let mut save = save(1);
        let packed = save.write().expect("packed");
        let cut = &packed[..packed.len() - 9];
        for damaged in [
            "",
            "{",
            "[]",
            "7",
            r#"{ "save": 7 }"#,
            r#"{ "save": { "history": [7] } }"#,
            "zlib:",
            "zlib:?",
            cut,
        ] {
            let said = StoredSave::read(damaged).expect_err(damaged);
            assert!(said.starts_with("the save is damaged"), "{said}");
        }
        save.save.format = SAVE_FORMAT + 1;
        let said = StoredSave::read(&save.write().expect("packed")).expect_err("newer");
        assert!(said.contains("newer version"), "{said}");
    }

    #[test]
    fn keys_tell_games_apart() {
        let keys = Keys::new("com.example.a");
        assert_eq!(keys.slot(&keys.save("3")), Some("3"));
        assert_eq!(keys.slot(&keys.profile()), None);
        assert_eq!(keys.slot(&keys.damaged_profile()), None);
        assert_eq!(keys.slot(&Keys::new("com.example.ab").save("3")), None);
    }
}
