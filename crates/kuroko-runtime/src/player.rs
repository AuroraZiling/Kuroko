//! One player at one game: the VM, its sound and its storage format.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use kuroko_audio::AudioBusConfig;
use kuroko_project::{AssetKind, MatchLevel, Sounds, TITLE_KEY};
use kuroko_vm::{
    AudioCommand, BacklogEntry, Beat, Decision, EntryView, Interrupt, MusicPiece, PersistentStore,
    Preferences, ReplayView, SavedBeat, StageCue, StageFrame, StageSnapshot, StoryMap, Tone,
    Transition, View, Visits, Vm, VmError, VoiceView,
};
use serde::{Deserialize, Serialize};

use crate::{
    game::{Game, GameError, GameInfo},
    language::best_match,
    remote::{RemoteCommand, RemoteEvent},
    save::{Keys, SaveInfo, StoredSave},
    sound::Sound,
};

/// How music fades between the title screen, the story and the music room.
const TITLE_FADE_MS: u32 = 800;
/// The largest and the smallest text, as multiples of the theme's.
const TEXT_SCALES: (f64, f64) = (0.75, 2.0);
/// The most time a player can have for a choice, as a multiple of the script's.
const MOST_TIME: f64 = 10.0;

/// One player at one game.
///
/// Every command that changes what is on stage returns a [`Step`] or a
/// [`Frame`]. Their `audio` is what the host has to play: nothing where the
/// player plays the sound itself.
pub struct Player {
    game: Game,
    vm: Vm,
    /// The player's own playthrough and profile while a scene is replayed in
    /// `vm`.
    aside: Option<Box<Vm>>,
    sound: Sound,
    /// The files of the interface's sounds.
    sounds: Sounds,
    keys: Keys,
    /// Whether the title screen's music plays.
    title_music: bool,
    /// Whether the music room plays a piece in the place of the usual music.
    room_music: bool,
    /// The scene the story was in last.
    scene: Option<String>,
    /// Where the player stood when the last save was kept, and what they had
    /// decided.
    kept: Option<(SavedBeat, Vec<Decision>)>,
    /// The profile changed since it was last handed out for storing.
    dirty: bool,
    /// What [`Visits::changes`] was when they were.
    visits: u32,
    /// Whether the current beat was reached the way the story goes.
    exact: bool,
    /// Whether conditions are known to be what is in the way there.
    barred: bool,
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
    /// Whether the game now saves by itself: the player came to a menu or into
    /// another scene. See [`autosave`](Player::autosave).
    pub autosave: bool,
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
    /// The scenes that can be read again, those not open yet included.
    pub replays: Vec<ReplayView>,
    /// The CGs, in script order.
    pub images: Vec<GalleryEntry>,
    /// The CGs as the gallery lays them out. Every one is in exactly one group.
    pub groups: Vec<GalleryGroup>,
    /// The endings, by id.
    pub endings: Vec<EndingEntry>,
    /// The music the player has heard, in the order of the music room.
    pub music: Vec<MusicEntry>,
    /// How many pieces there are, those not heard yet included.
    pub music_count: usize,
}

/// CGs that share a place in the gallery. One that shares its place with no
/// other is a group too.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GalleryGroup {
    /// The title, once the player has seen one of them.
    pub title: Option<String>,
    /// Their places in [`Gallery::images`].
    pub images: Vec<usize>,
}

/// A piece of the music room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MusicEntry {
    /// The key scripts use, for [`play_music`](Player::play_music).
    pub key: String,
    /// Its title.
    pub title: String,
    /// Who made it.
    pub composer: Option<String>,
}

/// What the interface makes a sound for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceSound {
    /// The pointer or the keyboard comes to a control.
    Move,
    /// A control is pressed.
    Press,
    /// The menu or a question opens.
    Open,
    /// It closes.
    Close,
}

/// What the page of the glossary shows.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Glossary {
    /// The entries of the words the player has met, by title.
    pub entries: Vec<EntryView>,
    /// How many entries there are, those not met yet included.
    pub count: usize,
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
            sounds: game.story.project().look().sounds,
            title_music: false,
            room_music: false,
            scene: None,
            kept: None,
            dirty: false,
            visits: 0,
            exact: true,
            barred: false,
            aside: None,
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

    /// The VM with the player's own playthrough and profile.
    fn own(&self) -> &Vm {
        self.aside.as_deref().unwrap_or(&self.vm)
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
            info.menu = self.game.menu_words(language);
        }
        info
    }

    /// The current beat in the player's languages.
    pub fn view(&self) -> View {
        without_cues(self.vm.view().clone())
    }

    /// The address of a file of the game.
    pub(crate) fn address(&self, path: &str) -> String {
        self.game.address(path)
    }

    /// The files of the game, if this device has them.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn files(&self) -> Option<Arc<kuroko_files::GameFiles>> {
        self.game.files.clone()
    }

    /// See [`Game::keep_packs`].
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn keep_packs(&self) -> impl FnOnce() -> std::io::Result<()> + Send + use<> {
        self.game.keep_packs()
    }

    /// Plays the game's sound on this device, if it has the files.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn play_sound(&mut self) {
        if let Some(files) = self.files() {
            self.sound = Sound::native(files, self.audio_config());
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
        if let Some(own) = self.aside.take() {
            self.vm = *own;
        }
        let persistent = std::mem::take(self.vm.persistent_mut());
        self.vm = Vm::new(story, persistent);
        self.exact = true;
        self.scene = None;
        self.kept = None;
        self.room_music = false;
        let mut commands = vec![AudioCommand::StopAll {
            fade_ms: TITLE_FADE_MS,
        }];
        let music = self.title_piece();
        self.title_music = music.is_some();
        commands.extend(music.map(play));
        self.sound.run(commands)
    }

    /// Starts a new game whose `@random` gives the same numbers every time, as
    /// tests and Studio need it.
    pub fn start(&mut self) -> Result<Step, VmError> {
        self.start_with(0)
    }

    /// Starts a new game with the `@random` numbers that `seed` leads to.
    pub fn start_with(&mut self, seed: u32) -> Result<Step, VmError> {
        self.not_replaying("start a new game")?;
        let transition = self.vm.start_with(seed)?;
        Ok(self.arrive(transition))
    }

    /// Goes on from a line, a pause or a video.
    pub fn advance(&mut self) -> Result<Step, VmError> {
        let transition = self.vm.step_advance()?;
        Ok(self.go_on(transition))
    }

    /// Goes on while the player skips. A beat they may skip is settled at once,
    /// without its staging, voice and sound effects, and the step is
    /// `instant`; at any other the story plays on as after an
    /// [`advance`](Self::advance).
    pub fn skip_ahead(&mut self) -> Result<Step, VmError> {
        let mut transition = self.vm.step_advance()?;
        if self.vm.may_skip() {
            transition.frames = vec![self.vm.skip()];
            transition.instant = true;
        }
        Ok(self.go_on(transition))
    }

    /// Goes on to the next menu, call, ending or unread line, which is shown
    /// at once.
    pub fn next_choice(&mut self) -> Result<Step, VmError> {
        let transition = self.vm.skip_to_choice()?;
        Ok(self.go_on(transition))
    }

    /// Goes back to the last menu, where the player can choose again.
    /// [`VmError::NoEarlierChoice`] when it is too far back or there is none:
    /// then see [`is_last_choice`](Self::is_last_choice).
    pub fn previous_choice(&mut self) -> Result<Step, VmError> {
        let transition = self.vm.rollback_to_choice()?;
        Ok(self.arrive(transition))
    }

    /// Chooses an option of the menu, by [`index`](kuroko_vm::OptionView::index).
    pub fn choose(&mut self, index: usize) -> Result<Step, VmError> {
        let transition = self.vm.choose(index)?;
        Ok(self.go_on(transition))
    }

    /// Ends the suspended call `id` with what it returned.
    pub fn resume_call(&mut self, id: u32, result: &serde_json::Value) -> Result<Step, VmError> {
        let transition = self.vm.resume_call(id, result)?;
        Ok(self.go_on(transition))
    }

    /// Goes back `steps` beats, or as far as possible.
    pub fn rollback(&mut self, steps: usize) -> Result<Step, VmError> {
        let transition = self.vm.rollback(steps)?;
        Ok(self.arrive(transition))
    }

    /// Goes on from a save.
    pub fn load(&mut self, stored: &StoredSave) -> Result<Step, VmError> {
        self.not_replaying("load")?;
        let outcome = self.vm.load(&stored.save)?;
        self.exact = true;
        self.keep(stored);
        let mut step = self.arrive(outcome.transition);
        step.level = Some(outcome.level);
        Ok(step)
    }

    /// The map of the story, as far as the player may see it. `None` in a game
    /// without one.
    pub fn story_map(&self) -> Option<StoryMap> {
        self.own().story_map()
    }

    /// Goes back to the last visit to `part`, a
    /// [`MapPart::id`](kuroko_vm::MapPart::id), as if a save made there was
    /// loaded.
    pub fn revisit(&mut self, part: &str) -> Result<Step, VmError> {
        self.not_replaying("go back")?;
        let outcome = self.vm.revisit(part)?;
        self.exact = true;
        self.kept = None;
        let mut step = self.arrive(outcome.transition);
        step.level = Some(outcome.level);
        Ok(step)
    }

    /// Reads the scene at this place of [`Gallery::replays`] again. The story
    /// waits meanwhile, and nothing that happens there is kept: neither what it
    /// changes nor what it finds. See [`end_replay`](Self::end_replay).
    pub fn replay(&mut self, replay: usize, seed: u32) -> Result<Step, VmError> {
        let missing = || VmError::UnknownAnchor(format!("the replay {replay}"));
        let mut vm = self.own().replay(replay).ok_or_else(missing)?;
        let transition = vm.start_with(seed)?;
        let own = std::mem::replace(&mut self.vm, vm);
        self.aside.get_or_insert_with(|| Box::new(own));
        let mut step = self.arrive(transition);
        step.autosave = false;
        Ok(step)
    }

    /// Whether a scene is being read again.
    pub fn replaying(&self) -> bool {
        self.aside.is_some()
    }

    /// Goes back from a replay to where the player was in the story. `None` when
    /// that was the title screen: then call [`title`](Self::title).
    pub fn end_replay(&mut self) -> Option<Step> {
        let own = *self.aside.take()?;
        let replay = std::mem::replace(&mut self.vm, own);
        if matches!(self.vm.view().beat, Beat::Ready) {
            return None;
        }
        let transition = self.vm.come_back(&replay);
        Some(self.arrive(transition))
    }

    /// Ends a replay for a command that puts the story somewhere else.
    fn drop_replay(&mut self) {
        if let Some(mut own) = self.aside.take() {
            own.hear(&self.vm);
            self.vm = *own;
        }
    }

    /// A replay changes nothing the player has, and stays apart from it.
    fn not_replaying(&self, command: &'static str) -> Result<(), VmError> {
        let state = "a scene that is replayed";
        match self.aside {
            Some(_) => Err(VmError::WrongState { command, state }),
            None => Ok(()),
        }
    }

    /// Does what Studio asks. `None` when nothing on stage changes, as when a
    /// project is reloaded on the title screen. Studio's steps are not the
    /// player's: the game does not save for them.
    pub fn remote(&mut self, command: RemoteCommand) -> Result<Option<Step>, RemoteError> {
        let moves = matches!(
            command,
            RemoteCommand::Start | RemoteCommand::Jump { .. } | RemoteCommand::Reload { .. }
        );
        if moves {
            self.drop_replay();
        }
        let mut step = match command {
            RemoteCommand::Start => self.start()?,
            RemoteCommand::Advance => self.advance()?,
            RemoteCommand::Choose { index } => self.choose(index)?,
            RemoteCommand::Rollback { steps } => self.rollback(steps)?,
            RemoteCommand::Jump { anchor } => {
                let outcome = self.vm.jump_to_anchor(&anchor)?;
                (self.exact, self.barred) = (outcome.exact, outcome.barred);
                let mut step = self.arrive(outcome.transition);
                step.level = Some(outcome.level);
                step
            }
            RemoteCommand::Reload { bundle } => {
                return Ok(self.reload(Game::from_source(&bundle)?)?);
            }
            RemoteCommand::Set { name, value } => {
                let transition = self.vm.set_variable(&name, value)?;
                self.arrive(transition)
            }
        };
        step.autosave = false;
        // Nor does it when they close it there.
        if let Ok(stored) = self.save(0) {
            self.keep(&stored);
        }
        Ok(Some(step))
    }

    /// Takes an edited version of the game and stays at the current beat.
    /// `None` on the title screen, where nothing changes.
    pub fn reload(&mut self, game: Game) -> Result<Option<Step>, VmError> {
        let outcome = self.vm.reload(Arc::clone(&game.story))?;
        self.game.story = game.story;
        self.sounds = self.game.story.project().look().sounds;
        let Some(outcome) = outcome else {
            return Ok(None);
        };
        (self.exact, self.barred) = (outcome.exact, outcome.barred);
        let mut step = self.arrive(outcome.transition);
        step.level = Some(outcome.level);
        Ok(Some(step))
    }

    /// The step of a beat the player came to by going on.
    fn go_on(&mut self, transition: Transition) -> Step {
        let before = self.scene.clone();
        let mut step = self.arrive(transition);
        let menu = matches!(step.view.beat, Beat::Choice(_));
        step.autosave = self.aside.is_none() && (menu || self.scene != before);
        step
    }

    /// The step of a beat the player came to in any way.
    fn arrive(&mut self, transition: Transition) -> Step {
        // At a pause or a video a player would be saved before it, in the scene
        // they left.
        let passing = matches!(
            transition.view.beat,
            Beat::Wait(_) | Beat::Video(_) | Beat::Ended(_)
        );
        if !passing && let Some(anchor) = self.vm.anchor() {
            self.scene = Some(anchor.scene);
        }
        self.step(transition)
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
        let mut first = self.vm.next_frame().or(frames.into_iter().next());
        let title = std::mem::take(&mut self.title_music);
        let room = std::mem::take(&mut self.room_music);
        if let Some(first) = first.as_mut() {
            // The story's own music takes the place of the title's when it
            // begins. The music room's covers it, so it has to be given back.
            let begins = |command: &AudioCommand| matches!(command, AudioCommand::PlayBgm { .. });
            let silent = self.vm.stage().bgm.is_none();
            if (title && silent) || (room && !first.audio.iter().any(begins)) {
                first.audio.insert(0, self.usual_music());
            }
        }
        Step {
            frame: self.frame(first.expect("a transition has a frame")),
            view: without_cues(view),
            instant,
            notices,
            level: None,
            autosave: false,
        }
    }

    fn title_piece(&self) -> Option<MusicPiece> {
        Some(MusicPiece {
            key: TITLE_KEY.to_owned(),
            path: Some(self.game.title_asset(AssetKind::Bgm)?),
            loop_start: None,
            loop_end: None,
        })
    }

    /// Gives back the music that belongs to where the player is.
    fn usual_music(&self) -> AudioCommand {
        let fade_ms = TITLE_FADE_MS;
        if let Some(bgm) = self.vm.stage().bgm.clone() {
            return AudioCommand::PlayBgm {
                key: bgm.key,
                path: bgm.path,
                fade_ms,
                volume: bgm.volume,
                loop_start: bgm.loop_start,
                loop_end: bgm.loop_end,
                tone: bgm.tone,
                next: bgm.next,
            };
        }
        match self.title_piece().filter(|_| self.title_music) {
            Some(piece) => play(piece),
            None => AudioCommand::StopBgm { fade_ms },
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

    /// How far the mouths of the characters are open whose voices play on this
    /// device, from 0 to 1, by their ids.
    pub fn mouths(&mut self) -> BTreeMap<String, f64> {
        self.sound.mouths()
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

    /// Plays a piece of the [music room](Gallery::music) in the place of the
    /// usual music, or gives that back. The story does not know of it.
    pub fn play_music(&mut self, key: Option<&str>) -> Vec<AudioCommand> {
        let piece = key.and_then(|key| {
            let heard = |piece: &MusicPiece| piece.key == key && self.has_heard(key);
            self.game.music().find(heard)
        });
        let command = match piece {
            Some(piece) => play(piece),
            None if self.room_music => self.usual_music(),
            None => return Vec::new(),
        };
        self.room_music =
            matches!(&command, AudioCommand::PlayBgm { key: played, .. } if key == Some(played));
        self.sound.run(vec![command])
    }

    /// Makes a sound of the interface, if the theme has one for it.
    pub fn interface_sound(&mut self, of: InterfaceSound) -> Vec<AudioCommand> {
        let sound = match of {
            InterfaceSound::Move => &self.sounds.over,
            InterfaceSound::Press => &self.sounds.press,
            InterfaceSound::Open => &self.sounds.open,
            InterfaceSound::Close => &self.sounds.close,
        };
        let command = sound.clone();
        let command = command.map(|path| AudioCommand::PlayInterface { path });
        self.sound.run(command.into_iter().collect())
    }

    /// The title screen's music plays before anything is heard.
    fn has_heard(&self, key: &str) -> bool {
        key == TITLE_KEY || self.own().persistent().heard_bgm.contains(key)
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
            &mut preferences.interface_volume,
            &mut preferences.box_opacity,
        ] {
            unit(volume);
        }
        for voice in preferences.voices.values_mut() {
            unit(&mut voice.volume);
        }
        let (smallest, largest) = TEXT_SCALES;
        preferences.text_scale = preferences.text_scale.clamp(smallest, largest);
        preferences.text_speed = preferences.text_speed.clamp(0.0, 1000.0);
        preferences.auto_delay_ms = preferences.auto_delay_ms.min(60_000);
        preferences.choice_time = preferences.choice_time.clamp(0.0, MOST_TIME);
        let voicing = &mut preferences.self_voicing;
        voicing.speed = voicing.speed.clamp(0.5, 3.0);
        for vm in self.aside.as_deref_mut().into_iter().chain([&mut self.vm]) {
            vm.persistent_mut().preferences = preferences.clone();
            vm.retell();
        }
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
        let profile = self.own().persistent();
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
        let told = &self.game.story.project().manifest.music;
        let pieces: Vec<_> = self.game.music().collect();
        let heard = pieces.iter().filter(|piece| self.has_heard(&piece.key));
        let music = heard.map(|piece| {
            let told = told.get(&piece.key);
            let title = told.and_then(|told| told.title.as_deref());
            let title = title.unwrap_or(match piece.key.as_str() {
                TITLE_KEY => &self.game.story.project().manifest.title,
                key => key,
            });
            MusicEntry {
                key: piece.key.clone(),
                title: self.vm.title(title),
                composer: told.and_then(|told| told.composer.clone()),
            }
        });
        Gallery {
            replays: self.own().replays(),
            groups: self.gallery_groups(),
            images: images.collect(),
            endings: endings.collect(),
            music: music.collect(),
            music_count: pieces.len(),
        }
    }

    /// The words the player has met that they can look up.
    pub fn glossary(&self) -> Glossary {
        Glossary {
            entries: self.vm.glossary(),
            count: self.game.story.project().glossary.len(),
        }
    }

    /// The groups of the gallery, each where its first picture is in the
    /// scripts.
    fn gallery_groups(&self) -> Vec<GalleryGroup> {
        let images = self.game.story.gallery();
        let place = |key: &String| images.iter().position(|image| image.key == *key);
        let mut placed = BTreeSet::new();
        let mut groups: Vec<_> = Vec::new();
        for group in &self.game.story.project().manifest.gallery.groups {
            let places = group.cgs.iter().filter_map(place);
            let places: Vec<usize> = places.filter(|place| placed.insert(*place)).collect();
            let unlocked = &self.own().persistent().unlocked_cgs;
            let seen = places
                .iter()
                .any(|place| unlocked.contains(&images[*place].key));
            let title = group.title.as_deref().filter(|_| seen);
            groups.push(GalleryGroup {
                title: title.map(|title| self.vm.title(title)),
                images: places,
            });
        }
        let alone = (0..images.len()).filter(|place| !placed.contains(place));
        groups.extend(alone.map(|place| GalleryGroup {
            title: None,
            images: vec![place],
        }));
        groups.retain(|group| !group.images.is_empty());
        groups.sort_by_key(|group| group.images.iter().min().copied());
        groups
    }

    /// What the call returns when its component is missing.
    pub fn mock_return(&self, target: &str) -> serde_json::Value {
        let calls = &self.game.story.project().extensions.calls;
        let mock = calls.get(target).and_then(|call| call.mock_return.as_ref());
        serde_json::to_value(mock).unwrap_or_default()
    }

    // Storage

    /// Takes a stored profile, and says whether it was whole. Of a damaged one
    /// the player keeps what can be read, and [`take_profile`](Self::take_profile)
    /// gives that: put the damaged one away before.
    pub fn restore(&mut self, profile: &str) -> bool {
        let (stored, whole) = PersistentStore::read(profile);
        self.vm = Vm::new(Arc::clone(&self.game.story), stored);
        self.dirty |= !whole;
        self.sound.configure(self.audio_config());
        whole
    }

    /// The profile, if it changed since the last time.
    pub fn take_profile(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.dirty) {
            return None;
        }
        serde_json::to_string(self.own().persistent()).ok()
    }

    /// Takes what the device has of the last visits to the labels of the story.
    pub fn restore_visits(&mut self, visits: Visits) {
        self.vm.persistent_mut().visits = visits;
        self.visits = 0;
    }

    /// The last visits to the labels of the story, if there was one since the
    /// last time.
    pub fn take_visits(&mut self) -> Option<Visits> {
        let visits = &self.own().persistent().visits;
        let changes = visits.changes();
        if changes == self.visits {
            return None;
        }
        let visits = visits.clone();
        self.visits = changes;
        Some(visits)
    }

    /// Says that what [`take_profile`](Self::take_profile) gave could not be
    /// stored, so that it is given again.
    pub fn keep_profile(&mut self) {
        self.dirty = true;
    }

    /// Saves the current beat.
    pub fn save(&self, timestamp_ms: u64) -> Result<StoredSave, VmError> {
        self.not_replaying("save")?;
        let save = self.vm.save(kuroko_vm::SaveInfo {
            timestamp_ms,
            thumbnail: None,
        })?;
        Ok(StoredSave::new(save, &self.vm.snapshot()))
    }

    /// The save the game makes by itself, if there is anything to save that is
    /// not [kept](Self::keep) already and the player wants it to.
    pub fn autosave(&self, timestamp_ms: u64) -> Option<StoredSave> {
        if !self.preferences().autosave {
            return None;
        }
        // Where there is nothing to save, nothing is lost.
        let stored = self.save(timestamp_ms).ok()?;
        let save = &stored.save;
        let kept = self.kept.as_ref();
        let kept = kept.is_some_and(|(beat, made)| *beat == save.beat && *made == save.decisions);
        // The first beat of a new game is as good as a new game.
        (!kept && save.beat.beats > 0).then_some(stored)
    }

    /// Says that a save of the current beat is on the device.
    pub fn keep(&mut self, stored: &StoredSave) {
        let save = &stored.save;
        self.kept = Some((save.beat.clone(), save.decisions.clone()));
    }

    /// Says that what was [kept](Self::keep) at last is not on the device.
    pub fn forget_kept(&mut self) {
        self.kept = None;
    }

    /// Whether `stored` was made at the last menu the player chose at: loading
    /// it is going back there.
    pub fn is_last_choice(&self, stored: &StoredSave) -> bool {
        self.vm.is_last_choice(&stored.save)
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
            barred: !self.exact && self.barred,
            by_hand: self.vm.is_by_hand(),
        }
    }
}

/// Plays a piece in full, from its beginning.
fn play(piece: MusicPiece) -> AudioCommand {
    AudioCommand::PlayBgm {
        key: piece.key,
        path: piece.path,
        fade_ms: TITLE_FADE_MS,
        volume: 1.0,
        loop_start: piece.loop_start,
        loop_end: piece.loop_end,
        tone: Tone::default(),
        next: None,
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
