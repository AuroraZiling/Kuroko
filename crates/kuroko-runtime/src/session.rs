//! The class TSX plays a game with.

use std::time::Duration;

use nsh_core::{JsonValue, prelude::*, storage::Storage, time::unix_ms};
use serde::{Serialize, de::DeserializeOwned};

use crate::{game::Game, player::Player, save::StoredSave};

/// How often the end of a voice line is looked for.
const VOICE_POLL: Duration = Duration::from_millis(50);

/// One player at one game.
#[class]
pub struct KurokoSession {
    player: Player,
}

/// For Rust: a session over a player the caller made.
impl KurokoSession {
    /// A session with this player.
    pub fn of(player: Player) -> Self {
        Self { player }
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
        Ok(Self {
            player: Player::new(game),
        })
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

    // Commands

    /// Ends the story and plays the title screen's music; what the host has
    /// to play.
    pub fn title(&mut self) -> JsonValue {
        json(&self.player.title())
    }

    /// Starts a new game.
    pub fn start(&mut self) -> Result<JsonValue, String> {
        result(self.player.start())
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

    /// Plays a voice line of the backlog again; what the host has to play.
    pub fn replay_voice(&mut self, voice: JsonValue) -> Result<JsonValue, String> {
        let voice = parse(voice)?;
        Ok(json(&self.player.replay_voice(voice)))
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

    /// The CGs and endings, and which of them the player has found.
    pub fn gallery(&self) -> JsonValue {
        json(&self.player.gallery())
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
        let whole = this.with_mut(|session| session.player.restore(&profile));
        if !whole {
            let key = keys.damaged_profile();
            log::warn!("the player's profile is damaged; it is kept as `{key}`");
            if let Err(error) = Storage::set_item(key, profile) {
                log::error!("the damaged profile was not kept: {error}");
            }
        }
        whole
    }

    /// Keeps the player's profile on the device, if it changed.
    pub async fn flush(this: Instance<Self>) -> Result<(), String> {
        let (key, profile) = this.with_mut(|session| {
            let profile = session.player.take_profile();
            (session.player.keys().profile(), profile)
        });
        let Some(profile) = profile else {
            return Ok(());
        };
        Storage::set_item(key, profile).map_err(|error| {
            this.with_mut(|session| session.player.keep_profile());
            message(error)
        })
    }

    /// Saves the current beat in `slot`; what the slot then shows, or `null`
    /// when the device has no room for it. The slot then keeps what it had.
    pub async fn save(this: Instance<Self>, slot: String) -> Result<JsonValue, String> {
        let (key, stored) = this.with(|session| {
            let stored = session.player.save(unix_ms() as u64);
            (session.player.keys().save(&slot), stored)
        });
        let stored = stored.map_err(message)?;
        let text = stored.write().map_err(message)?;
        if let Err(error) = Storage::set_item(key, text) {
            log::warn!("slot {slot}: {error}");
            return Ok(JsonValue::Null);
        }
        Ok(json(
            &this.with(|session| session.player.save_info(&slot, stored)),
        ))
    }

    /// Goes on from the save in `slot`.
    pub async fn load(this: Instance<Self>, slot: String) -> Result<JsonValue, String> {
        let key = this.with(|session| session.player.keys().save(&slot));
        let text = Storage::get_item(&key).ok_or("the slot is empty")?;
        let stored = StoredSave::read(&text)?;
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

    /// Empties `slot`.
    pub async fn delete_save(this: Instance<Self>, slot: String) {
        let key = this.with(|session| session.player.keys().save(&slot));
        Storage::remove_item(&key);
    }
}

#[cfg(target_arch = "wasm32")]
fn open(_: Option<String>) -> Result<KurokoSession, String> {
    Err("a browser cannot read folders: open a game with `new KurokoSession(bundle)`".to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn open(folder: Option<String>) -> Result<KurokoSession, String> {
    let folder = folder.map_or_else(Game::folder, Into::into);
    let mut player = Player::new(Game::from_folder(&folder).map_err(message)?);
    player.play_sound();
    Ok(KurokoSession { player })
}

#[cfg(target_arch = "wasm32")]
fn read(_: &Player, _: &str) -> impl Future<Output = Result<Vec<u8>, String>> + use<> {
    std::future::ready(Err("a browser cannot read files of a folder".to_owned()))
}

/// The bytes of a file of the game.
#[cfg(not(target_arch = "wasm32"))]
fn read(player: &Player, file: &str) -> impl Future<Output = Result<Vec<u8>, String>> + use<> {
    let path = player.root().map(|root| root.join(file));
    async move {
        let path = path.ok_or("the game is not in a folder")?;
        let data = blocking(move || std::fs::read(path));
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
