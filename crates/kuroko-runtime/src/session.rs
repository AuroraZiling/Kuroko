//! The class TSX plays a game with.

use std::{collections::BTreeMap, time::Duration};

use kuroko_project::AssetKind;
use kuroko_vm::{Visits, VmError};
use nsh_core::{JsonValue, element::Later, prelude::*, storage::Storage, time::unix_ms};
use serde::{Serialize, de::DeserializeOwned};

use crate::{
    game::Game,
    player::Player,
    save::{self, Import, Keys, StoredSave},
};

/// How often the end of a voice line is looked for.
const VOICE_POLL: Duration = Duration::from_millis(50);

/// One player at one game.
#[class]
pub struct KurokoSession {
    player: Player,
    /// The slot the game saved in by itself last.
    auto_slot: Option<&'static str>,
}

/// For Rust: a session over a player the caller made.
impl KurokoSession {
    /// A session with this player.
    pub fn of(player: Player) -> Self {
        Self {
            player,
            auto_slot: None,
        }
    }

    /// The player.
    pub fn player(&mut self) -> &mut Player {
        &mut self.player
    }
}

#[class]
impl KurokoSession {
    /// Opens a game from the text of its `game.json`. The host plays its
    /// sound.
    pub fn new(bundle: String) -> Result<Self, String> {
        let game = Game::from_bundle(&bundle).map_err(message)?;
        Ok(Self::of(Player::new(game)))
    }

    /// Opens the game in `folder`, or the one that came with this player, and
    /// plays its sound on this device. Throws on the web, where games are
    /// opened with `new`.
    pub fn open(folder: Option<String>) -> Result<KurokoSession, String> {
        open(folder)
    }

    /// What there is to know about the game before it starts, in the player's
    /// language.
    #[getter]
    pub fn game(&self) -> JsonValue {
        json(&self.player.info())
    }

    /// The current beat in the player's languages, as after a change of them.
    /// The story does not move.
    #[getter]
    pub fn view(&self) -> JsonValue {
        json(&self.player.view())
    }

    /// The address of the file `path` of the game: where this device has the
    /// game a `file:` URL, with a `#` and a name after it when the file is in
    /// an archive, which `packed` reads; else a part of an address, from the
    /// game's folder on.
    pub fn address(&self, path: String) -> String {
        self.player.address(&path)
    }

    /// The file, project-relative, of the asset that scripts call `key`;
    /// `null` where the game has none, or knows no such `kind`.
    pub fn asset(&self, kind: String, key: String) -> Option<String> {
        let kind = AssetKind::named(&kind)?;
        let project = self.player.vm().story().project();
        project.asset(kind, &key).map(str::to_owned)
    }

    /// The records of a collection in the player's language, for the game's own
    /// screens: `Vm::records`.
    pub fn records(&self, collection: String) -> JsonValue {
        json(&self.player.vm().records(&collection))
    }

    /// The content of a file of the game, for one that views cannot be given
    /// the address of. Throws on the web.
    pub fn packed(&self, path: String) -> Result<Vec<u8>, String> {
        packed(&self.player, &path)
    }

    /// Copies the packs beside the program to where an update of the program
    /// leaves them. There are none on the web.
    pub async fn keep_packs(this: Instance<Self>) -> Result<(), String> {
        this.with(|session| keep_packs(&session.player)).await
    }

    // Commands

    /// Ends the story and plays the title screen's music; what the host has
    /// to play.
    pub fn title(&mut self) -> JsonValue {
        json(&self.player.title())
    }

    /// Starts a new game. Its `@random` gives other numbers than the last.
    pub fn start(&mut self) -> Result<JsonValue, String> {
        // The low bits are those that differ from one game to the next.
        result(self.player.start_with(unix_ms() as u64 as u32))
    }

    /// Goes on from a line, a pause or a video.
    pub fn advance(&mut self) -> Result<JsonValue, String> {
        result(self.player.advance())
    }

    /// Goes on while the player skips: past a beat they may skip without its
    /// staging and sounds, and the step is `instant`; else as `advance`.
    pub fn skip_ahead(&mut self) -> Result<JsonValue, String> {
        result(self.player.skip_ahead())
    }

    /// Chooses the option with this `index`.
    pub fn choose(&mut self, index: u32) -> Result<JsonValue, String> {
        result(self.player.choose(index as usize))
    }

    /// Ends the suspended call `id` with what it returned.
    pub fn resume_call(&mut self, id: u32, value: JsonValue) -> Result<JsonValue, String> {
        result(self.player.resume_call(id, &value))
    }

    /// Goes back `steps` beats, or as far as possible.
    pub fn rollback(&mut self, steps: u32) -> Result<JsonValue, String> {
        result(self.player.rollback(steps as usize))
    }

    /// Goes on to the next menu, call, ending or unread line, which is shown
    /// at once.
    pub fn next_choice(&mut self) -> Result<JsonValue, String> {
        result(self.player.next_choice())
    }

    /// Goes back to the last menu, or `null` when it is too far back or there
    /// is none. Then `choiceSave` may have it.
    pub fn previous_choice(&mut self) -> Result<JsonValue, String> {
        match self.player.previous_choice() {
            Err(VmError::NoEarlierChoice) => Ok(JsonValue::Null),
            step => result(step),
        }
    }

    /// Does what Studio asks; `null` when nothing on stage changes.
    pub fn remote(&mut self, command: JsonValue) -> Result<JsonValue, String> {
        let command = parse(command)?;
        result(self.player.remote(command))
    }

    /// What Studio hears after each step.
    pub fn report(&self) -> JsonValue {
        json(&self.player.report())
    }

    // Playing a step

    /// The next staging frame of the current step, or `null`.
    pub fn next_frame(&mut self) -> JsonValue {
        json(&self.player.next_frame())
    }

    /// The staging of the line's next cue mark, or `null`.
    pub fn next_cue(&mut self) -> JsonValue {
        json(&self.player.next_cue())
    }

    /// Reports that the line is fully shown, or that the pause or video is
    /// over.
    pub fn finish_beat(&mut self) {
        self.player.finish_beat();
    }

    /// What a click does while the beat is still under way.
    pub fn interrupt(&mut self) -> JsonValue {
        json(&self.player.interrupt())
    }

    // Sound

    /// Resolves once no voice line plays on this device.
    pub async fn voice_end(this: Instance<Self>) {
        while this.with_mut(|session| session.player.voice_playing()) {
            timer(VOICE_POLL).await;
        }
    }

    /// How far the mouths of the characters are open whose voices play on this
    /// device, from 0 to 1, by their ids.
    pub fn mouths(&mut self) -> JsonValue {
        json(&self.player.mouths())
    }

    /// Plays a voice line of the backlog again; what the host has to play.
    pub fn replay_voice(&mut self, voice: JsonValue) -> Result<JsonValue, String> {
        let voice = parse(voice)?;
        Ok(json(&self.player.replay_voice(voice)))
    }

    /// Plays a piece the gallery lists in the place of the usual music, or
    /// gives that back without a `key`; what the host has to play.
    pub fn play_music(&mut self, key: Option<String>) -> JsonValue {
        json(&self.player.play_music(key.as_deref()))
    }

    /// Makes the interface's sound for `"move"`, `"press"`, `"open"` or
    /// `"close"`, if the theme has one; what the host has to play.
    pub fn interface_sound(&mut self, of: String) -> Result<JsonValue, String> {
        let of = parse(JsonValue::String(of))?;
        Ok(json(&self.player.interface_sound(of)))
    }

    /// The settings of the audio layer, for a host that plays the sound.
    pub fn audio_config(&self) -> JsonValue {
        json(&self.player.audio_config())
    }

    // Menus

    /// The player's settings.
    pub fn preferences(&self) -> JsonValue {
        json(self.player.preferences())
    }

    /// Changes the player's settings.
    pub fn set_preferences(&mut self, preferences: JsonValue) -> Result<(), String> {
        self.player.set_preferences(parse(preferences)?);
        Ok(())
    }

    /// Tells the story in the first of the device's languages the game has,
    /// for a player who has not chosen one.
    pub fn greet(&mut self, languages: Vec<String>) {
        self.player.greet(&languages);
    }

    /// The lines the player can go back to, oldest first.
    pub fn backlog(&self) -> JsonValue {
        json(&self.player.backlog())
    }

    /// The map of the story as far as the player may see it, or `null` in a
    /// game without one.
    pub fn story_map(&self) -> JsonValue {
        json(&self.player.story_map())
    }

    /// Goes back to the last visit to `part`, the `id` of a part of the map.
    pub fn revisit(&mut self, part: String) -> Result<JsonValue, String> {
        result(self.player.revisit(&part))
    }

    /// Reads a scene of the gallery again, by its place in `replays`. The story
    /// waits, and nothing that happens there is kept.
    pub fn replay(&mut self, replay: u32) -> Result<JsonValue, String> {
        result(self.player.replay(replay as usize, unix_ms() as u64 as u32))
    }

    /// Whether a scene of the gallery is being read again.
    #[getter]
    pub fn replaying(&self) -> bool {
        self.player.replaying()
    }

    /// Goes back from a replay to where the story waits, or gives `null` when
    /// that is the title screen: then call `title`.
    pub fn end_replay(&mut self) -> JsonValue {
        json(&self.player.end_replay())
    }

    /// The CGs, the endings and the music, and which of them the player has
    /// found.
    pub fn gallery(&self) -> JsonValue {
        json(&self.player.gallery())
    }

    /// The entries of the glossary that the player has met, and how many there
    /// are.
    pub fn glossary(&self) -> JsonValue {
        json(&self.player.glossary())
    }

    /// The entry of the glossary that a word in the text leads to.
    pub fn term(&self, key: String) -> JsonValue {
        json(&self.player.vm().term(&key))
    }

    /// The files the next five beats use, nearest first, for loading them
    /// ahead of time. Sounds this device plays itself are being loaded.
    pub fn upcoming(&mut self) -> Vec<String> {
        self.player.upcoming()
    }

    /// The story's variables by name, `persistent.` ones included.
    pub fn variables(&self) -> JsonValue {
        json(&self.player.vm().variables())
    }

    /// What a call returns when its component is missing.
    pub fn mock_return(&self, target: String) -> JsonValue {
        self.player.mock_return(&target)
    }

    /// Makes a font file of the game known to this device's text; the name of
    /// its family. Throws on the web, where the page loads its fonts itself.
    pub async fn register_font(this: Instance<Self>, file: String) -> Result<String, String> {
        register_font(this.with(|session| read(&session.player, &file)).await?).await
    }

    // Storage

    /// Takes the player's profile from the device. Await it before the first
    /// command. `false` when it was damaged: what could be read of it is
    /// taken, and the profile as it was is put away.
    pub async fn restore(this: Instance<Self>) -> bool {
        let keys = this.with(|session| session.player.keys().clone());
        let Some(profile) = Storage::get_item(&keys.profile()) else {
            return true;
        };
        let visits = Storage::get_item(&keys.visits());
        let visits = visits.and_then(|visits| save::read_visits(&visits));
        let whole = this.with_mut(|session| session.player.restore(&profile));
        if !whole {
            let key = keys.damaged_profile();
            log::warn!("the player's profile is damaged; it is kept as `{key}`");
            if let Err(error) = Storage::set_item(key, profile) {
                log::error!("the damaged profile was not kept: {error}");
            }
        }
        if let Some(visits) = visits {
            this.with_mut(|session| session.player.restore_visits(visits));
        }
        whole
    }

    /// Keeps the player's profile on the device, if it changed.
    pub async fn flush(this: Instance<Self>) -> Result<(), String> {
        let (keys, profile, visits) = this.with_mut(|session| {
            let player = &mut session.player;
            let (profile, visits) = (player.take_profile(), player.take_visits());
            (player.keys().clone(), profile, visits)
        });
        if let Some(profile) = profile
            && let Err(error) = Storage::set_item(keys.profile(), profile)
        {
            this.with_mut(|session| session.player.keep_profile());
            return Err(message(error));
        }
        if let Some(visits) = visits
            && let Some(visits) = pack_visits(visits).await
            && let Err(error) = Storage::set_item(keys.visits(), visits)
        {
            // The saves need the room more, and what is there is older.
            log::warn!("the ways back from the map are not kept: {error}");
        }
        Ok(())
    }

    /// Saves the current beat in `slot`; what the slot then shows, or `null`
    /// when the device has no room for it. The slot then keeps what it had.
    /// Throws when the save there is locked.
    pub async fn save(this: Instance<Self>, slot: String) -> Result<JsonValue, String> {
        let (keys, stored) = this.with(|session| {
            let stored = session.player.save(unix_ms() as u64);
            (session.player.keys().clone(), stored)
        });
        let stored = stored.map_err(message)?;
        unlocked(&keys, &slot)?;
        if !keep(&keys, &slot, &stored)? {
            return Ok(JsonValue::Null);
        }
        Ok(this.with_mut(|session| {
            session.player.keep(&stored);
            json(&session.player.save_info(&slot, stored))
        }))
    }

    /// Has the game save by itself, in the slots `auto-1` to `auto-3` in turn;
    /// what the slot then shows, or `null` when there is nothing new to save or
    /// the player does not want it. Rejects when the device has no room. What
    /// is saved is the moment of the call: the player may be leaving it.
    pub fn autosave(this: Instance<Self>) -> Later<JsonValue> {
        let taken = this.with_mut(|session| {
            let stored = session.player.autosave(unix_ms() as u64)?;
            session.player.keep(&stored);
            Some((session.player.keys().clone(), stored))
        });
        Later::new(async move {
            let Some((keys, stored)) = taken else {
                return Ok(JsonValue::Null);
            };
            let slot = match this.with(|session| session.auto_slot) {
                Some(last) => save::next_auto_slot(last),
                None => save::oldest_auto_slot(|slot| {
                    let held = held(&keys, slot);
                    held.map(|held| held.save.timestamp_ms)
                }),
            };
            if !keep(&keys, slot, &stored)? {
                this.with_mut(|session| session.player.forget_kept());
                return Err("the device has no room for the save".to_owned());
            }
            Ok(this.with_mut(|session| {
                session.auto_slot = Some(slot);
                json(&session.player.save_info(slot, stored))
            }))
        })
    }

    /// The slot the game saved in by itself at the last menu the player chose
    /// at, or `null`. For `null` of `previousChoice`.
    pub async fn choice_save(this: Instance<Self>) -> Option<String> {
        let keys = this.with(|session| session.player.keys().clone());
        let made_there = |slot: &&str| {
            let held = held(&keys, slot);
            held.is_some_and(|held| this.with(|session| session.player.is_last_choice(&held)))
        };
        save::auto_slots().find(made_there).map(str::to_owned)
    }

    /// Changes the `note` or whether the save in `slot` is `locked`; what the
    /// slot then shows. Throws for the slots the game itself writes over.
    pub async fn mark_save(
        this: Instance<Self>,
        slot: String,
        mark: JsonValue,
    ) -> Result<JsonValue, String> {
        let keys = this.with(|session| session.player.keys().clone());
        if save::is_transient(&slot) {
            return Err("the game itself writes over this slot".to_owned());
        }
        let mut stored = held(&keys, &slot).ok_or("the slot is empty")?;
        stored.mark(parse(mark)?);
        if !keep(&keys, &slot, &stored)? {
            return Err("the device has no room for the save".to_owned());
        }
        Ok(this.with(|session| json(&session.player.save_info(&slot, stored))))
    }

    /// Every save of this game as the text of one file, or `null` without any.
    pub async fn export_saves(this: Instance<Self>) -> Option<String> {
        let keys = this.with(|session| session.player.keys().clone());
        let saves: BTreeMap<_, _> = Storage::get_all_keys()
            .iter()
            .filter_map(|key| {
                let text = Storage::get_item(key)?;
                let slot = keys.slot(key)?;
                // A damaged one would have the whole file refused.
                StoredSave::read(&text).ok()?;
                Some((slot.to_owned(), text))
            })
            .collect();
        let game = this.with(|session| session.player.info());
        (!saves.is_empty()).then(|| save::write_file(&game.id, &game.title, saves))
    }

    /// Takes the saves of such a file into slots that are empty: the one each
    /// had, or the first of `slots` that is free. What came of it; unless all
    /// of it is good, nothing changes.
    pub async fn import_saves(
        this: Instance<Self>,
        text: String,
        slots: Vec<String>,
    ) -> Result<JsonValue, String> {
        let (keys, game) = this.with(|session| {
            let id = session.player.info().id;
            (session.player.keys().clone(), id)
        });
        Ok(json(&import(&keys, &game, &text, &slots)?))
    }

    /// Goes on from the save in `slot`.
    pub async fn load(this: Instance<Self>, slot: String) -> Result<JsonValue, String> {
        let key = this.with(|session| session.player.keys().save(&slot));
        let text = Storage::get_item(&key).ok_or("the slot is empty")?;
        let stored = StoredSave::read(&text).map_err(message)?;
        result(this.with_mut(|session| session.player.load(&stored)))
    }

    /// Every slot that holds a save of this game. Damaged ones are left out.
    pub async fn saves(this: Instance<Self>) -> JsonValue {
        let keys = this.with(|session| session.player.keys().clone());
        let info = |key: &String| {
            let slot = keys.slot(key)?;
            match StoredSave::read(&Storage::get_item(key)?) {
                Ok(stored) => Some(this.with(|session| session.player.save_info(slot, stored))),
                Err(error) => {
                    log::warn!("slot {slot}: {error}");
                    None
                }
            }
        };
        let saves: Vec<_> = Storage::get_all_keys().iter().filter_map(info).collect();
        json(&saves)
    }

    /// Empties `slot`. Throws when the save there is locked.
    pub async fn delete_save(this: Instance<Self>, slot: String) -> Result<(), String> {
        let keys = this.with_mut(|session| {
            // The game goes on with the slot that is empty.
            session.auto_slot = None;
            session.player.keys().clone()
        });
        unlocked(&keys, &slot)?;
        Storage::remove_item(&keys.save(&slot));
        Ok(())
    }
}

/// The save in `slot`, if there is one that can be read.
fn held(keys: &Keys, slot: &str) -> Option<StoredSave> {
    StoredSave::read(&Storage::get_item(&keys.save(slot))?).ok()
}

/// Refuses a slot whose save the player locked.
fn unlocked(keys: &Keys, slot: &str) -> Result<(), String> {
    match held(keys, slot).is_some_and(|held| held.locked) {
        true => Err("the save is locked".to_owned()),
        false => Ok(()),
    }
}

/// Writes a save, and says whether the device had room for it.
fn keep(keys: &Keys, slot: &str, stored: &StoredSave) -> Result<bool, String> {
    let text = stored.write().map_err(message)?;
    let (key, visits) = (keys.save(slot), keys.visits());
    let mut kept = Storage::set_item(key.clone(), text.clone());
    if kept.is_err() && Storage::get_item(&visits).is_some() {
        // A save is worth more than the ways back from the map.
        Storage::remove_item(&visits);
        kept = Storage::set_item(key, text);
    }
    if let Err(error) = &kept {
        log::warn!("slot {slot}: {error}");
    }
    Ok(kept.is_ok())
}

fn import(keys: &Keys, game: &str, text: &str, slots: &[String]) -> Result<Import, String> {
    let incoming = match save::read_file(text, game) {
        Ok(incoming) => incoming,
        Err(refused) => return Ok(refused),
    };
    let stored = Storage::get_all_keys();
    let taken = stored.iter().filter_map(|key| keys.slot(key));
    let taken = taken.map(str::to_owned).collect();
    let saves = stored.iter().filter_map(|key| {
        let slot = keys.slot(key)?;
        Some((slot.to_owned(), held(keys, slot)?))
    });
    let (new, known) = match save::place(incoming, &saves.collect(), &taken, slots) {
        Ok(placed) => placed,
        Err(refused) => return Ok(refused),
    };
    for (at, (slot, stored)) in new.iter().enumerate() {
        if !keep(keys, slot, stored)? {
            for (slot, _) in &new[..at] {
                Storage::remove_item(&keys.save(slot));
            }
            return Ok(Import::Full);
        }
    }
    Ok(Import::Added {
        added: new.len(),
        known,
    })
}

/// Packs the visits, which may be many, where nobody waits for it.
#[cfg(not(target_arch = "wasm32"))]
async fn pack_visits(visits: Visits) -> Option<String> {
    blocking(move || save::write_visits(visits)).await.ok()?
}

#[cfg(target_arch = "wasm32")]
async fn pack_visits(visits: Visits) -> Option<String> {
    save::write_visits(visits)
}

#[cfg(target_arch = "wasm32")]
fn open(_: Option<String>) -> Result<KurokoSession, String> {
    Err("a browser cannot read folders: open a game with `new KurokoSession(bundle)`".to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn open(folder: Option<String>) -> Result<KurokoSession, String> {
    let folder = folder.map_or_else(Game::folder, Into::into);
    let data = nsh_core::data_dir();
    let game = Game::open(&folder, data.as_deref()).map_err(message)?;
    let mut player = Player::new(game);
    player.play_sound();
    Ok(KurokoSession::of(player))
}

#[cfg(target_arch = "wasm32")]
fn read(_: &Player, _: &str) -> impl Future<Output = Result<Vec<u8>, String>> + use<> {
    std::future::ready(Err("a browser cannot read files of a folder".to_owned()))
}

#[cfg(target_arch = "wasm32")]
fn packed(_: &Player, _: &str) -> Result<Vec<u8>, String> {
    Err("a browser cannot read files of a folder".to_owned())
}

#[cfg(target_arch = "wasm32")]
fn keep_packs(_: &Player) -> impl Future<Output = Result<(), String>> + use<> {
    std::future::ready(Ok(()))
}

#[cfg(not(target_arch = "wasm32"))]
fn keep_packs(player: &Player) -> impl Future<Output = Result<(), String>> + use<> {
    let kept = blocking(player.keep_packs());
    async move { kept.await.map_err(message)?.map_err(message) }
}

#[cfg(not(target_arch = "wasm32"))]
fn packed(player: &Player, file: &str) -> Result<Vec<u8>, String> {
    let files = player.files().ok_or("the game is not in a folder")?;
    files
        .read(file)
        .map_err(|error| format!("`{file}`: {error}"))
}

/// The bytes of a file of the game.
#[cfg(not(target_arch = "wasm32"))]
fn read(player: &Player, file: &str) -> impl Future<Output = Result<Vec<u8>, String>> + use<> {
    let (files, file) = (player.files(), file.to_owned());
    async move {
        let files = files.ok_or("the game is not in a folder")?;
        let data = blocking(move || files.read(&file));
        data.await.map_err(message)?.map_err(message)
    }
}

/// The types here always have a JSON form.
fn json(value: &impl Serialize) -> JsonValue {
    serde_json::to_value(value).unwrap_or_default()
}

fn result<T: Serialize, E: ToString>(value: Result<T, E>) -> Result<JsonValue, String> {
    value.map(|value| json(&value)).map_err(message)
}

fn parse<T: DeserializeOwned>(value: JsonValue) -> Result<T, String> {
    serde_json::from_value(value).map_err(message)
}

fn message(error: impl ToString) -> String {
    error.to_string()
}
