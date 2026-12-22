//! One player at one game: the VM, its sound and its storage format.

use std::sync::Arc;

use kuroko_audio::AudioBusConfig;
use kuroko_project::{AssetKind, MatchLevel};
use kuroko_vm::{
    AudioCommand, BacklogEntry, Beat, Interrupt, PersistentStore, Preferences, SaveSlot, StageCue,
    StageFrame, StageSnapshot, Transition, View, Vm, VmError, VoiceView,
};
use serde::Serialize;

use crate::{
    game::{Game, GameError, GameInfo},
    language::best_match,
    remote::{RemoteCommand, RemoteEvent},
    save::{Keys, SaveInfo, StoredSave},
    sound::Sound,
};

/// How music fades between the title screen and the story.
const TITLE_FADE_MS: u32 = 800;

/// One player at one game.
///
/// Every command that changes what is on stage returns a [`Step`] or a
/// [`Frame`]. Their `audio` is what the host has to play: nothing where the
/// player plays the sound itself.
pub struct Player {
    game: Game,
    vm: Vm,
    sound: Sound,
    keys: Keys,
    /// Whether the title screen's music plays.
    title_music: bool,
    /// The profile changed since it was last handed out for storing.
    dirty: bool,
    /// Whether the current beat was reached the way the story goes.
    exact: bool,
}

/// A command's result: the way to the next beat, and the beat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    /// The first staging frame. Ask for the others with
    /// [`next_frame`](Player::next_frame), each when the one before has held
    /// for its time. The beat starts with the last.
    pub frame: Frame,
    /// The beat.
    pub view: View,
    /// Whether everything is shown at once, as after a rollback.
    pub instant: bool,
    /// Problems in the script that were passed over.
    pub notices: Vec<String>,
    /// How well a save or an anchor was found again in the script.
    pub level: Option<MatchLevel>,
}

/// One step of staging.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frame {
    /// The stage once the step is done.
    pub snapshot: StageSnapshot,
    /// How the changes are animated.
    pub cues: Vec<StageCue>,
    /// What the host plays.
    pub audio: Vec<AudioCommand>,
    /// How long until the next frame, in milliseconds.
    pub hold_ms: u32,
    /// Whether no other frame follows.
    pub last: bool,
}

/// What a click did while a beat was still under way.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Click {
    /// Everything snapped to its end.
    Snapped {
        /// The settled stage.
        frame: Box<Frame>,
    },
    /// Nothing was under way: advance.
    Settled,
    /// The script does not let the player cut this short.
    Locked,
}

/// What the gallery shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Gallery {
    /// The CGs, in script order.
    pub images: Vec<GalleryEntry>,
    /// The endings, by id.
    pub endings: Vec<EndingEntry>,
}

/// A CG of the gallery. One not unlocked yet keeps its secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GalleryEntry {
    /// The key scripts use; empty while locked.
    pub key: String,
    /// What it should show, for the placeholder.
    pub description: Option<String>,
    /// The file.
    pub path: Option<String>,
    /// Whether the player has seen it.
    pub unlocked: bool,
}

/// An ending of the gallery. One not reached yet keeps its secrets.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndingEntry {
    /// Its title.
    pub title: Option<String>,
    /// Whether the player has reached it.
    pub reached: bool,
}

impl Player {
    /// A player whose sound the host plays.
    pub fn new(game: Game) -> Self {
        let vm = Vm::new(Arc::clone(&game.story), PersistentStore::default());
        Self {
            keys: Keys::new(&game.story.project().manifest.id),
            sound: Sound::Host,
            title_music: false,
            dirty: false,
            exact: true,
            vm,
            game,
        }
    }

    /// The game.
    pub fn game(&self) -> &Game {
        &self.game
    }

    /// The VM.
    pub fn vm(&self) -> &Vm {
        &self.vm
    }

    /// What the player shows of the game, in their language.
    pub fn info(&self) -> GameInfo {
        let mut info = self.game.info();
        info.title = self.vm.title(&info.title);
        for character in &mut info.cast {
            character.name = self.vm.name(&character.name);
        }
        let chosen = self.preferences().language.as_ref();
        let known = |tag: &&String| info.languages.iter().any(|known| known.tag == **tag);
        if let Some(language) = chosen.filter(known) {
            info.language.clone_from(language);
        }
        info
    }

    /// The current beat in the player's languages.
    pub fn view(&self) -> View {
        without_cues(self.vm.view().clone())
    }

    /// Plays the game's sound on this device, if its folder is known.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn play_sound(&mut self) {
        if let Some(root) = &self.game.root {
            self.sound = Sound::native(root, self.audio_config());
        }
    }

    /// Leaves the sound to the host again.
    pub fn mute(&mut self) {
        self.sound = Sound::Host;
    }

    // Commands

    /// Shows the title screen: ends the story and plays the title's music.
    pub fn title(&mut self) -> Vec<AudioCommand> {
        let story = Arc::clone(&self.game.story);
        let persistent = std::mem::take(self.vm.persistent_mut());
        self.vm = Vm::new(story, persistent);
        self.exact = true;
        let mut commands = vec![AudioCommand::StopAll {
            fade_ms: TITLE_FADE_MS,
        }];
        let music = self.game.title_asset(AssetKind::Bgm);
        self.title_music = music.is_some();
        commands.extend(music.map(|path| AudioCommand::PlayBgm {
            key: "title".to_owned(),
            path: Some(path),
            fade_ms: TITLE_FADE_MS,
            volume: 1.0,
            loop_start: None,
            loop_end: None,
        }));
        self.sound.run(commands)
    }

    /// Starts a new game.
    pub fn start(&mut self) -> Result<Step, VmError> {
        let transition = self.vm.start()?;
        Ok(self.step(transition))
    }

    /// Goes on from a line, a pause or a video.
    pub fn advance(&mut self) -> Result<Step, VmError> {
        let transition = self.vm.step_advance()?;
        Ok(self.step(transition))
    }

    /// Goes on while the player skips. A beat they may skip is settled at once,
    /// without its staging, voice and sound effects, and the step is
    /// `instant`; at any other the story plays on as after an
    /// [`advance`](Self::advance).
    pub fn skip_ahead(&mut self) -> Result<Step, VmError> {
        let mut transition = self.vm.step_advance()?;
        let view = &transition.view;
        let passes = matches!(view.beat, Beat::Line(_) | Beat::Wait(_) | Beat::Video(_))
            && (view.seen || self.preferences().skip_unread);
        if passes {
            transition.frames = vec![self.vm.skip()];
            transition.instant = true;
        }
        Ok(self.step(transition))
    }

    /// Chooses an option of the menu, by [`index`](kuroko_vm::OptionView::index).
    pub fn choose(&mut self, index: usize) -> Result<Step, VmError> {
        let transition = self.vm.choose(index)?;
        Ok(self.step(transition))
    }

    /// Ends the suspended call `id` with what it returned.
    pub fn resume_call(&mut self, id: u32, result: &serde_json::Value) -> Result<Step, VmError> {
        let transition = self.vm.resume_call(id, result)?;
        Ok(self.step(transition))
    }

    /// Goes back `steps` beats, or as far as possible.
    pub fn rollback(&mut self, steps: usize) -> Result<Step, VmError> {
        let transition = self.vm.rollback(steps)?;
        Ok(self.step(transition))
    }

    /// Goes on from a save.
    pub fn load(&mut self, stored: &StoredSave) -> Result<Step, VmError> {
        let outcome = self.vm.load(&stored.save)?;
        self.exact = true;
        let mut step = self.step(outcome.transition);
        step.level = Some(outcome.level);
        Ok(step)
    }

    /// Does what Studio asks. `None` when nothing on stage changes, as when a
    /// project is reloaded on the title screen.
    pub fn remote(&mut self, command: RemoteCommand) -> Result<Option<Step>, RemoteError> {
        let step = match command {
            RemoteCommand::Start => self.start()?,
            RemoteCommand::Advance => self.advance()?,
            RemoteCommand::Choose { index } => self.choose(index)?,
            RemoteCommand::Rollback { steps } => self.rollback(steps)?,
            RemoteCommand::Jump { anchor } => {
                let outcome = self.vm.jump_to_anchor(&anchor)?;
                self.exact = outcome.exact;
                let mut step = self.step(outcome.transition);
                step.level = Some(outcome.level);
                step
            }
            RemoteCommand::Reload { bundle } => {
                return Ok(self.reload(Game::from_source(&bundle)?)?);
            }
        };
        Ok(Some(step))
    }

    /// Takes an edited version of the game and stays at the current beat.
    /// `None` on the title screen, where nothing changes.
    pub fn reload(&mut self, game: Game) -> Result<Option<Step>, VmError> {
        let outcome = self.vm.reload(Arc::clone(&game.story))?;
        self.game.story = game.story;
        let Some(outcome) = outcome else {
            return Ok(None);
        };
        self.exact = outcome.exact;
        let mut step = self.step(outcome.transition);
        step.level = Some(outcome.level);
        Ok(Some(step))
    }

    fn step(&mut self, transition: Transition) -> Step {
        self.dirty = true;
        let Transition {
            frames,
            view,
            instant,
            notices,
        } = transition;
        // The VM keeps the frames of a transition that plays, and none of one
        // that shows everything at once.
        let first = self.vm.next_frame().or(frames.into_iter().next());
        let mut frame = self.frame(first.expect("a transition has a frame"));
        if std::mem::take(&mut self.title_music) {
            let end = AudioCommand::StopBgm {
                fade_ms: TITLE_FADE_MS,
            };
            // The story's own music has just taken the place of the title's.
            let stage = &self.vm.stage().bgm;
            if stage.is_none() {
                frame.audio.splice(0..0, self.sound.run(vec![end]));
            }
        }
        Step {
            frame,
            view: without_cues(view),
            instant,
            notices,
            level: None,
        }
    }

    // Playing a step

    /// The next staging frame of the current step.
    pub fn next_frame(&mut self) -> Option<Frame> {
        let frame = self.vm.next_frame()?;
        Some(self.frame(frame))
    }

    /// The staging of the line's next cue mark.
    pub fn next_cue(&mut self) -> Option<Frame> {
        let frame = self.vm.next_cue()?;
        Some(self.frame(frame))
    }

    /// Reports that the line is fully shown, or that the pause or video is
    /// over.
    pub fn finish_beat(&mut self) {
        self.vm.finish_beat();
    }

    /// What a click does while the beat is still under way.
    pub fn interrupt(&mut self) -> Click {
        match self.vm.interrupt() {
            Interrupt::Snapped(frame) => Click::Snapped {
                frame: Box::new(self.frame(*frame)),
            },
            Interrupt::Settled => Click::Settled,
            Interrupt::Locked => Click::Locked,
        }
    }

    fn frame(&mut self, frame: StageFrame) -> Frame {
        Frame {
            snapshot: frame.snapshot,
            cues: frame.cues,
            audio: self.sound.run(frame.audio),
            hold_ms: frame.hold_ms,
            last: !self.vm.has_frames(),
        }
    }

    // Sound

    /// Whether a voice line plays on this device. Ask until it does not:
    /// asking is also what lets the music come back up.
    pub fn voice_playing(&mut self) -> bool {
        self.sound.voice_playing()
    }

    /// Plays a voice line of the backlog again.
    pub fn replay_voice(&mut self, voice: VoiceView) -> Vec<AudioCommand> {
        let cast = &self.game.story.project().cast;
        let card = voice.character.as_deref().and_then(|id| cast.get(id));
        let command = AudioCommand::PlayVoice {
            gain: card.map_or(1.0, |card| card.voice_gain),
            key: voice.key,
            path: voice.path,
            character: voice.character,
        };
        self.sound.run(vec![command])
    }

    /// The settings of the audio layer.
    pub fn audio_config(&self) -> AudioBusConfig {
        let audio = &self.game.story.project().manifest.audio;
        AudioBusConfig::new(
            &self.vm.persistent().preferences,
            audio.voice_ducking_db,
            audio.voice_interrupt_on_advance,
        )
    }

    // Menus

    /// The player's settings.
    pub fn preferences(&self) -> &Preferences {
        &self.vm.persistent().preferences
    }

    /// Changes the settings; values outside their range are held to it.
    pub fn set_preferences(&mut self, mut preferences: Preferences) {
        let unit = |volume: &mut f64| *volume = volume.clamp(0.0, 1.0);
        for volume in [
            &mut preferences.master_volume,
            &mut preferences.bgm_volume,
            &mut preferences.bgs_volume,
            &mut preferences.se_volume,
            &mut preferences.voice_volume,
        ] {
            unit(volume);
        }
        for voice in preferences.voices.values_mut() {
            unit(&mut voice.volume);
        }
        preferences.text_speed = preferences.text_speed.clamp(0.0, 1000.0);
        preferences.auto_delay_ms = preferences.auto_delay_ms.min(60_000);
        self.vm.persistent_mut().preferences = preferences;
        self.vm.retell();
        self.dirty = true;
        self.sound.configure(self.audio_config());
    }

    /// Tells the story in the first of these languages the game has, for a
    /// player who has not chosen one. They are the device's, best first.
    pub fn greet(&mut self, languages: &[String]) {
        if self.preferences().language.is_some() {
            return;
        }
        let offered = self.game.story.project().languages();
        if let Some(language) = best_match(languages, &offered) {
            self.vm.persistent_mut().preferences.language = Some(language.to_owned());
            self.vm.retell();
            self.dirty = true;
        }
    }

    /// The files the next beats use, nearest first. The sounds among them that
    /// this device plays itself are being loaded.
    pub fn upcoming(&mut self) -> Vec<String> {
        let files = self.vm.upcoming_assets();
        self.sound.preload(&files);
        files
    }

    /// The lines the player can go back to, oldest first.
    pub fn backlog(&self) -> Vec<BacklogEntry> {
        self.vm.backlog()
    }

    /// The CGs and endings, and which of them the player has found.
    pub fn gallery(&self) -> Gallery {
        let profile = self.vm.persistent();
        let images = self.game.story.gallery().iter().map(|image| {
            let unlocked = profile.unlocked_cgs.contains(&image.key);
            GalleryEntry {
                key: if unlocked {
                    image.key.clone()
                } else {
                    String::new()
                },
                description: image.description.clone().filter(|_| unlocked),
                path: image.path.clone().filter(|_| unlocked),
                unlocked,
            }
        });
        let endings = self.game.story.endings().iter().map(|ending| {
            let reached = profile.endings.contains(&ending.id);
            EndingEntry {
                title: reached.then(|| self.vm.title(ending.title.as_ref().unwrap_or(&ending.id))),
                reached,
            }
        });
        Gallery {
            images: images.collect(),
            endings: endings.collect(),
        }
    }

    /// What the call returns when its component is missing.
    pub fn mock_return(&self, target: &str) -> serde_json::Value {
        let calls = &self.game.story.project().extensions.calls;
        let mock = calls.get(target).and_then(|call| call.mock_return.as_ref());
        serde_json::to_value(mock).unwrap_or_default()
    }

    // Storage

    /// Takes a stored profile. One that cannot be read is given up.
    pub fn restore(&mut self, profile: &str) {
        let stored: PersistentStore = match serde_json::from_str(profile) {
            Ok(stored) => stored,
            Err(error) => {
                log::warn!("the player's profile cannot be read and starts over: {error}");
                return;
            }
        };
        self.vm = Vm::new(Arc::clone(&self.game.story), stored);
        self.sound.configure(self.audio_config());
    }

    /// The profile, if it changed since the last time.
    pub fn take_profile(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        serde_json::to_string(self.vm.persistent()).ok()
    }

    /// Saves the current beat.
    pub fn save(&self, timestamp_ms: u64) -> Result<StoredSave, VmError> {
        let save = self.vm.save(kuroko_vm::SaveInfo {
            timestamp_ms,
            thumbnail: None,
        })?;
        Ok(StoredSave::new(save, &self.vm.snapshot()))
    }

    /// What the screens show of a save, in the player's language. The line is
    /// as it was read.
    pub fn save_info(&self, slot: &str, stored: StoredSave) -> SaveInfo {
        let mut info = stored.info(slot);
        info.scene_title = self.vm.title(&info.scene_title);
        info.label_title = info.label_title.map(|title| self.vm.title(&title));
        info
    }

    pub(crate) fn keys(&self) -> &Keys {
        &self.keys
    }

    // Studio

    /// What Studio hears after each step.
    pub fn report(&self) -> RemoteEvent {
        RemoteEvent::Beat {
            anchor: self.vm.anchor(),
            exact: self.exact,
        }
    }
}

/// The staging inside a line comes from [`next_cue`](Player::next_cue), when
/// it is time.
fn without_cues(mut view: View) -> View {
    if let Beat::Line(line) = &mut view.beat {
        line.cues.clear();
    }
    view
}

/// Why Studio's command failed.
#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    /// The story cannot do it.
    #[error(transparent)]
    Story(#[from] VmError),
    /// The project cannot be loaded.
    #[error(transparent)]
    Game(#[from] GameError),
}

/// Compares the format before the rest, so that a newer save is refused for
/// its version and not for a field.
pub(crate) fn read_save(text: &str) -> Result<StoredSave, String> {
    let stored: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("the save is damaged: {error}"))?;
    let format = stored["save"]["format"].as_u64().unwrap_or_default();
    if format > u64::from(kuroko_vm::SAVE_FORMAT) {
        return Err("the save was made by a newer version of the engine".to_owned());
    }
    let save: SaveSlot = serde_json::from_value(stored["save"].clone())
        .map_err(|error| format!("the save is damaged: {error}"))?;
    Ok(StoredSave {
        save,
        stage: stored["stage"].clone(),
    })
}
