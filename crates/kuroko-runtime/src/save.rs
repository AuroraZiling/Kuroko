//! What is kept on the device: the profile and the saves of a game.

use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD};
use kuroko_vm::{SAVE_FORMAT, SaveSlot, StageSnapshot, Visits};
use miniz_oxide::{deflate::compress_to_vec_zlib, inflate::decompress_to_vec_zlib_with_limit};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What a save that is packed begins with; one that is not begins with `{`.
const PACKED: &str = "zlib:";
/// How hard packing tries, out of 10.
const EFFORT: u8 = 6;
/// The largest text a packed save may hold: far more than a device keeps.
const LARGEST: usize = 64 * 1024 * 1024;
/// The most the last visits to labels take: a fifth of what a device keeps for
/// the game, so that they fit beside its saves.
const LARGEST_VISITS: usize = 1024 * 1024;
/// The version of a file of saves.
const FILE_FORMAT: u32 = 1;
/// The largest file of saves that is read: a device keeps less than that.
const LARGEST_FILE: usize = 16 * 1024 * 1024;
/// The slots the game saves in by itself, each in its turn.
const AUTO_SLOTS: [&str; 3] = ["auto-1", "auto-2", "auto-3"];
/// The slot that one press saves in.
const QUICK_SLOT: &str = "quick";
/// The longest note a save has, in characters.
const LONGEST_NOTE: usize = 80;

/// A save as it is stored: the VM's, and the stage for its picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredSave {
    /// The VM's save.
    pub save: SaveSlot,
    /// The settled stage when it was made, a [`StageSnapshot`]. Only the
    /// picture of the slot needs it, so another version's may be anything.
    pub stage: serde_json::Value,
    /// What the player wrote about it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Whether it can be neither replaced nor deleted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}

/// Why a stored save cannot be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SaveError {
    /// It is not what was written.
    #[error("the save is damaged: {0}")]
    Damaged(String),
    /// Another version wrote it, and this one does not know what it means.
    #[error("the save was made by a newer version of the engine")]
    Newer,
}

/// What becomes of a save the player marks; what is absent stays as it is.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mark {
    /// What the player writes about it.
    pub note: Option<String>,
    /// Whether it can be neither replaced nor deleted.
    pub locked: Option<bool>,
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
    /// What the player wrote about it.
    pub note: String,
    /// Whether it can be neither replaced nor deleted.
    pub locked: bool,
}

/// What came of reading in a file of saves. All but [`Added`](Self::Added)
/// changed nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Import {
    /// The saves are in slots that were empty.
    Added {
        /// How many.
        added: usize,
        /// How many more the device had already.
        known: usize,
    },
    /// It is no file of saves, or a damaged one.
    Damaged,
    /// It is from another game.
    Foreign {
        /// That game's title.
        title: String,
    },
    /// A newer version made it.
    Newer,
    /// There are not enough empty slots.
    NoSlots {
        /// How many there are.
        free: usize,
        /// How many it takes.
        needed: usize,
    },
    /// The device has no room for them.
    Full,
}

impl StoredSave {
    pub(crate) fn new(save: SaveSlot, stage: &StageSnapshot) -> Self {
        Self {
            save,
            stage: serde_json::to_value(stage).unwrap_or_default(),
            note: String::new(),
            locked: false,
        }
    }

    /// Changes what the player may.
    pub(crate) fn mark(&mut self, mark: Mark) {
        if let Some(note) = mark.note {
            self.note = note.trim().chars().take(LONGEST_NOTE).collect();
        }
        self.locked = mark.locked.unwrap_or(self.locked);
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
        Ok(pack(&serde_json::to_vec(&stored)?))
    }

    /// Reads what [`write`](Self::write) made, or the JSON alone. The error is
    /// for the player.
    pub fn read(text: &str) -> Result<Self, SaveError> {
        let damaged = |error: &dyn std::fmt::Display| SaveError::Damaged(error.to_string());
        let mut stored: Value = match text.strip_prefix(PACKED) {
            None => serde_json::from_str(text),
            Some(packed) => serde_json::from_slice(&unpack(packed).map_err(SaveError::Damaged)?),
        }
        .map_err(|error| damaged(&error))?;
        // The format is compared before the rest, so that a newer save is refused
        // for its version and not for a field.
        let format = stored["save"]["format"].as_u64().unwrap_or_default();
        if format > u64::from(SAVE_FORMAT) {
            return Err(SaveError::Newer);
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
            note: self.note,
            locked: self.locked,
        }
    }
}

/// Packs what the device keeps of something large.
fn pack(text: &[u8]) -> String {
    let packed = compress_to_vec_zlib(text, EFFORT);
    format!("{PACKED}{}", STANDARD_NO_PAD.encode(packed))
}

/// Unpacks what follows [`PACKED`].
fn unpack(packed: &str) -> Result<Vec<u8>, String> {
    let packed = STANDARD_NO_PAD.decode(packed);
    let packed = packed.map_err(|error| error.to_string())?;
    decompress_to_vec_zlib_with_limit(&packed, LARGEST).map_err(|error| error.to_string())
}

/// The last visits to labels as the device keeps them. Where there are too many
/// for that, the oldest are not among them.
pub(crate) fn write_visits(mut visits: Visits) -> Option<String> {
    loop {
        let text = pack(&serde_json::to_vec(&visits).ok()?);
        if text.len() <= LARGEST_VISITS || visits.is_empty() {
            return Some(text);
        }
        visits.keep_newest(visits.len() * 3 / 4);
    }
}

/// Reads what [`write_visits`] made. `None` when it is damaged or newer: then
/// nothing is lost but the ways back.
pub(crate) fn read_visits(text: &str) -> Option<Visits> {
    Visits::read(&unpack(text.strip_prefix(PACKED)?).ok()?)
}

/// Whether `slot` is one the game itself writes over: such a save can be
/// neither locked nor given a note.
pub(crate) fn is_transient(slot: &str) -> bool {
    slot == QUICK_SLOT || AUTO_SLOTS.contains(&slot)
}

/// The slot the game saves in by itself after `last`.
pub(crate) fn next_auto_slot(last: &str) -> &'static str {
    let at = AUTO_SLOTS.iter().position(|slot| *slot == last);
    AUTO_SLOTS[at.map_or(0, |at| (at + 1) % AUTO_SLOTS.len())]
}

/// The slot the game saves in by itself, where it does not know which it was
/// last: an empty one, else the one with the oldest save. `held` gives the time
/// of the save in a slot.
pub(crate) fn oldest_auto_slot(held: impl Fn(&str) -> Option<u64>) -> &'static str {
    let oldest = AUTO_SLOTS.into_iter().min_by_key(|slot| held(slot));
    oldest.unwrap_or(AUTO_SLOTS[0])
}

/// The slots the game saves in by itself.
pub(crate) fn auto_slots() -> impl Iterator<Item = &'static str> {
    AUTO_SLOTS.into_iter()
}

/// A file of saves, for another device.
#[derive(Serialize, Deserialize)]
struct SaveFile {
    /// [`FILE_FORMAT`].
    kuroko_saves: u32,
    /// The game's id.
    game: String,
    /// The game's title, for a player who opens it in another.
    title: String,
    /// The saves by slot, each as a device keeps it.
    saves: BTreeMap<String, String>,
}

/// Writes a file of these saves, each as the device keeps it.
pub(crate) fn write_file(game: &str, title: &str, saves: BTreeMap<String, String>) -> String {
    let file = SaveFile {
        kuroko_saves: FILE_FORMAT,
        game: game.to_owned(),
        title: title.to_owned(),
        saves,
    };
    serde_json::to_string(&file).unwrap_or_default()
}

/// Reads a file of saves of the game `game`: all of them, or none.
pub(crate) fn read_file(text: &str, game: &str) -> Result<BTreeMap<String, StoredSave>, Import> {
    if text.len() > LARGEST_FILE {
        return Err(Import::Damaged);
    }
    let file: Value = serde_json::from_str(text).map_err(|_| Import::Damaged)?;
    // The version is compared before the rest, as it is in a save.
    match file["kuroko_saves"].as_u64() {
        Some(version) if version > u64::from(FILE_FORMAT) => return Err(Import::Newer),
        Some(_) => {}
        None => return Err(Import::Damaged),
    }
    let file: SaveFile = serde_json::from_value(file).map_err(|_| Import::Damaged)?;
    let foreign = Import::Foreign { title: file.title };
    if file.game != game {
        return Err(foreign);
    }
    let mut saves = BTreeMap::new();
    for (slot, text) in file.saves {
        let stored = StoredSave::read(&text).map_err(|error| match error {
            SaveError::Newer => Import::Newer,
            SaveError::Damaged(_) => Import::Damaged,
        })?;
        if stored.save.game != game {
            return Err(foreign);
        }
        saves.insert(slot, stored);
    }
    Ok(saves)
}

/// Finds an empty slot for each save the device does not have: its own, or the
/// first of `slots` that is free. The second value is how many it has.
pub(crate) fn place(
    incoming: BTreeMap<String, StoredSave>,
    held: &BTreeMap<String, StoredSave>,
    taken: &BTreeSet<String>,
    slots: &[String],
) -> Result<(Vec<(String, StoredSave)>, usize), Import> {
    let count = incoming.len();
    let new = |stored: &StoredSave| held.values().all(|held| held.save != stored.save);
    let mut new: Vec<_> = incoming
        .into_iter()
        .filter(|(_, stored)| new(stored))
        .collect();
    let known = count - new.len();
    new.sort_by_key(|(_, stored)| stored.save.timestamp_ms);
    let mut free: Vec<&String> = slots.iter().filter(|slot| !taken.contains(*slot)).collect();
    if new.len() > free.len() {
        return Err(Import::NoSlots {
            free: free.len(),
            needed: new.len(),
        });
    }
    free.retain(|slot| !new.iter().any(|(own, _)| own == *slot));
    let mut free = free.into_iter();
    for (slot, _) in &mut new {
        // There are as many as there are saves without a slot of their own.
        let own = !taken.contains(slot) && slots.contains(slot);
        if let Some(other) = (!own).then(|| free.next()).flatten() {
            slot.clone_from(other);
        }
    }
    Ok((new, known))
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

    /// Where the last visits to labels are.
    pub(crate) fn visits(&self) -> String {
        format!("{}:visits", self.game)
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
        let lines = (0..60).map(|n| format!("@set chapter.variable_0 += {n}\nLine {n}.\n\n"));
        let mut vm = vm(
            variables,
            &format!("## start\n{}", lines.collect::<String>()),
        );
        for _ in 0..50 {
            vm.step_advance().expect("it goes on");
        }
        let slot = vm.save(kuroko_vm::SaveInfo::default()).expect("a save");
        StoredSave::new(slot, &vm.snapshot())
    }

    /// A game with this many variables, each with a value of its own, at the
    /// start of `scene`.
    fn vm(variables: usize, scene: &str) -> Vm {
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
            "variables": variables, "flowchart": "visited",
        });
        let source = MemorySource::new()
            .with("kuroko.json", manifest.to_string())
            .with("scenes/a.scene.md", scene);
        let story = Story::new(Project::load(&source).expect("a game").project);
        let mut vm = Vm::new(Arc::new(story), PersistentStore::default());
        vm.start().expect("it starts");
        vm
    }

    #[test]
    fn the_visits_of_a_large_game_fit_beside_its_saves() {
        // As many labels as a long novel has, each with some change of its own.
        const LABELS: usize = 1500;
        let labels = (0..LABELS).map(|n| {
            format!(
                "## l{n} | Part {n}\n@set chapter.variable_0 += {n}\n@set chapter.variable_2 = \"{n}\"\n\
                 @bg place_{n}\n@show rin\n**rin**: This is the {n}th thing that is said.\n\n"
            )
        });
        let scene = format!("## start\n{}", labels.collect::<String>());
        let mut vm = vm(3000, &scene);
        while vm.ending().is_none() {
            vm.step_advance().expect("it goes on");
        }
        let visits = vm.persistent().visits.clone();
        assert_eq!(visits.len(), LABELS);
        let text = write_visits(visits).expect("packed");
        assert!(text.len() <= LARGEST_VISITS, "{} bytes", text.len());
        let read = read_visits(&text).expect("whole");
        assert_eq!(read.len(), LABELS, "{} bytes", text.len());
        vm.persistent_mut().visits = read;
        vm.revisit("a#l700").expect("it is known");
        let value = vm.vars().get("chapter.variable_2").map(ToString::to_string);
        assert_eq!(value.as_deref(), Some("700"));
        assert!(read_visits(&text[..text.len() - 9]).is_none() && read_visits("{}").is_none());
    }

    #[test]
    fn the_game_saves_in_its_slots_in_turn() {
        let held = |times: [Option<u64>; 3]| {
            move |slot: &str| times[AUTO_SLOTS.iter().position(|auto| *auto == slot).unwrap()]
        };
        assert_eq!(oldest_auto_slot(held([None, None, None])), "auto-1");
        assert_eq!(oldest_auto_slot(held([Some(5), None, None])), "auto-2");
        assert_eq!(
            oldest_auto_slot(held([Some(5), Some(3), Some(4)])),
            "auto-2"
        );
        assert_eq!(next_auto_slot("auto-2"), "auto-3");
        assert_eq!(next_auto_slot("auto-3"), "auto-1");
        assert!(is_transient("auto-3") && is_transient("quick") && !is_transient("3"));
    }

    fn at(time: u64) -> StoredSave {
        let mut save = save(1);
        save.save.timestamp_ms = time;
        save
    }

    #[test]
    fn a_file_of_saves_goes_to_another_device() {
        let mut marked = at(10);
        marked.mark(Mark {
            note: Some(format!("  {}", "é".repeat(100))),
            locked: Some(true),
        });
        assert_eq!(marked.note.chars().count(), LONGEST_NOTE);
        let saves = [("3", marked.clone()), ("auto-1", at(20)), ("quick", at(15))];
        let texts = saves
            .iter()
            .map(|(slot, save)| ((*slot).to_owned(), save.write().unwrap()));
        let file = write_file("a.b", "T", texts.collect());
        let read = read_file(&file, "a.b").expect("a file");
        assert_eq!(read["3"], marked);

        let slots: Vec<String> = (1..=4).map(|n| n.to_string()).collect();
        let place = |held: &[(&str, StoredSave)], slots: &[String]| {
            let held: BTreeMap<_, _> = held
                .iter()
                .map(|(slot, save)| ((*slot).to_owned(), save.clone()))
                .collect();
            let taken = held.keys().cloned().collect();
            let placed = place(read.clone(), &held, &taken, slots);
            placed.map(|(placed, known)| {
                let placed = placed
                    .into_iter()
                    .map(|(slot, save)| (slot, save.save.timestamp_ms));
                (placed.collect::<Vec<_>>(), known)
            })
        };
        let named = |placed: &[(&str, u64)]| -> Vec<(String, u64)> {
            placed
                .iter()
                .map(|(slot, time)| ((*slot).to_owned(), *time))
                .collect()
        };
        // Its own slot where that is empty, else the first that is.
        assert_eq!(
            place(&[], &slots),
            Ok((named(&[("3", 10), ("1", 15), ("2", 20)]), 0))
        );
        assert_eq!(
            place(&[("3", at(1))], &slots),
            Ok((named(&[("1", 10), ("2", 15), ("4", 20)]), 0))
        );
        // What the device has is not doubled.
        assert_eq!(
            place(&[("1", at(15)), ("3", at(10))], &slots),
            Ok((named(&[("2", 20)]), 2))
        );
        assert_eq!(
            place(&[("3", at(1)), ("4", at(2))], &slots),
            Err(Import::NoSlots { free: 2, needed: 3 })
        );
    }

    #[test]
    fn a_file_that_is_not_for_this_game_is_refused() {
        let saves = |save: StoredSave| BTreeMap::from([("1".to_owned(), save.write().unwrap())]);
        let file = write_file("a.b", "T", saves(at(1)));
        let foreign = || Import::Foreign {
            title: "T".to_owned(),
        };
        assert_eq!(read_file(&file, "c.d"), Err(foreign()));
        // One that only claims to be for it.
        let forged = file.replace("\"a.b\"", "\"c.d\"");
        assert_eq!(read_file(&forged, "c.d"), Err(foreign()));
        let newer = file.replace("\"kuroko_saves\":1", "\"kuroko_saves\":2");
        assert_eq!(read_file(&newer, "a.b"), Err(Import::Newer));
        let mut save = at(1);
        save.save.format = SAVE_FORMAT + 1;
        let newer = write_file("a.b", "T", saves(save));
        assert_eq!(read_file(&newer, "a.b"), Err(Import::Newer));
        for damaged in [
            "",
            "{}",
            "[1]",
            &file[..file.len() - 9],
            &file.replace("zlib:", "zlib:AAAA"),
            r#"{ "kuroko_saves": 1, "game": "a.b" }"#,
            r#"{ "kuroko_saves": 1, "game": "a.b", "title": "T", "saves": { "1": "{}" } }"#,
        ] {
            assert_eq!(read_file(damaged, "a.b"), Err(Import::Damaged), "{damaged}");
        }
    }

    #[test]
    fn every_slot_of_a_large_game_fits() {
        // Eight pages of six slots, the quick one and those of the game itself.
        const SLOTS: usize = 49 + AUTO_SLOTS.len();
        let save = save(3000);
        let plain = serde_json::to_string(&save).expect("JSON");
        assert!(plain.len() * SLOTS > QUOTA, "{} bytes", plain.len());
        let packed = save.write().expect("packed");
        assert!(packed.len() * SLOTS < QUOTA / 2, "{} bytes", packed.len());
        assert_eq!(StoredSave::read(&packed).as_ref(), Ok(&save));
        // Earlier saves are not packed.
        assert_eq!(StoredSave::read(&plain).as_ref(), Ok(&save));
        assert!(!plain.contains("\"note\"") && !plain.contains("\"locked\""));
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
            assert!(matches!(said, SaveError::Damaged(_)), "{said}");
        }
        save.save.format = SAVE_FORMAT + 1;
        let said = StoredSave::read(&save.write().expect("packed")).expect_err("newer");
        assert_eq!(said, SaveError::Newer);
    }

    #[test]
    fn keys_tell_games_apart() {
        let keys = Keys::new("com.example.a");
        assert_eq!(keys.slot(&keys.save("3")), Some("3"));
        assert_eq!(keys.slot(&keys.profile()), None);
        assert_eq!(keys.slot(&keys.damaged_profile()), None);
        assert_eq!(keys.slot(&keys.visits()), None);
        assert_eq!(keys.slot(&Keys::new("com.example.ab").save("3")), None);
    }
}
