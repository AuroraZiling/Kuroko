//! The bus state machine.

use std::collections::BTreeMap;

use kuroko_vm::{AudioCommand, Tone};
use serde::{Deserialize, Serialize};

use crate::config::{AudioBusConfig, amplitude};

/// How long a changed volume setting takes to arrive.
const SETTING_MS: u32 = 50;
/// How long a cut-off voice line takes to fade.
const VOICE_CUT_MS: u32 = 80;
/// How long music takes to duck under a voice.
const DUCK_MS: u32 = 150;
/// How long music takes to come back.
const UNDUCK_MS: u32 = 500;

/// One playing sound. Ids are never used twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SoundId(pub u32);

/// A volume of its own: every sound goes through its bus, then the master.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bus {
    /// Everything.
    Master,
    /// Music.
    Bgm,
    /// Ambience.
    Bgs,
    /// Sound effects.
    Se,
    /// Voices.
    Voice,
    /// The interface.
    Interface,
}

/// Every bus.
const BUSES: [Bus; 6] = [
    Bus::Master,
    Bus::Bgm,
    Bus::Bgs,
    Bus::Se,
    Bus::Voice,
    Bus::Interface,
];

/// Whether a sound repeats.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Repeat {
    /// It plays once.
    Once,
    /// It plays to `end`, then from `start` to `end` again and again.
    Loop {
        /// In seconds.
        start: f64,
        /// In seconds; `None` is the end of the file.
        end: Option<f64>,
    },
}

/// What an output does. Gains are amplitudes, and ramps are linear.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    /// Starts a sound.
    Start {
        /// Its id from now on.
        id: SoundId,
        /// Where it goes.
        bus: Bus,
        /// The project-relative file.
        path: String,
        /// Its own gain.
        gain: f64,
        /// How long it takes to get there from silence.
        fade_ms: u32,
        /// The playback rate.
        rate: f64,
        /// Whether it repeats.
        repeat: Repeat,
        /// Where it comes from, and how dull it is.
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
        /// The sound at whose end it starts, without a break; at once if that
        /// one does not play.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<SoundId>,
    },
    /// Fades a sound out and lets go of it.
    Stop {
        /// The sound.
        id: SoundId,
        /// The fade.
        fade_ms: u32,
    },
    /// Changes a sound's own gain.
    Gain {
        /// The sound.
        id: SoundId,
        /// The new gain.
        gain: f64,
        /// How long the change takes.
        ramp_ms: u32,
    },
    /// Changes where a sound comes from, and how dull it is.
    Tone {
        /// The sound.
        id: SoundId,
        /// The new tone.
        tone: Tone,
        /// How long the change takes.
        ramp_ms: u32,
    },
    /// Changes whether a sound repeats, wherever it is.
    Repeat {
        /// The sound.
        id: SoundId,
        /// Whether it does from now on.
        repeat: Repeat,
    },
    /// Changes the gain of a bus.
    Bus {
        /// The bus.
        bus: Bus,
        /// The new gain.
        gain: f64,
        /// How long the change takes.
        ramp_ms: u32,
    },
}

/// What the audio layer reports.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AudioEvent {
    /// A voice line played to its end, or could not be heard at all. One that
    /// was cut off or replaced reports nothing.
    VoiceEnded {
        /// The key scripts use.
        key: String,
    },
}

/// What a track plays.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    key: String,
    path: Option<String>,
    repeat: Repeat,
}

/// Music, an ambient loop, or a sound effect that repeats.
#[derive(Debug, Clone, PartialEq)]
struct Track {
    /// `None` when there is no file, or it could not be played.
    id: Option<SoundId>,
    piece: Piece,
    volume: f64,
    rate: f64,
    tone: Tone,
    /// What follows, and its id once it is known to the output.
    next: Option<(Option<SoundId>, Piece)>,
    /// The key of what came before, if this followed.
    after: Option<String>,
}

impl Track {
    fn new(piece: Piece, volume: f64, tone: Tone) -> Self {
        Self {
            id: None,
            piece,
            volume,
            rate: 1.0,
            tone,
            next: None,
            after: None,
        }
    }

    /// Goes on to what follows, if anything does.
    fn follow(&mut self) {
        self.id = None;
        if let Some((id, next)) = self.next.take() {
            let before = std::mem::replace(&mut self.piece, next);
            self.id = id;
            self.after = Some(before.key);
        }
    }

    /// Whether it already is what `new` asks for, or on its way there.
    fn is(&self, new: &Track) -> bool {
        let (ours, theirs) = (&self.piece, &new.piece);
        let queued = self.next.is_some() || new.next.is_some();
        self.id.is_some()
            && self.rate == new.rate
            && (&ours.key, &ours.path) == (&theirs.key, &theirs.path)
            && (queued || ours.repeat == theirs.repeat)
    }

    /// Whether it is what follows in `new`, whose first piece is over.
    fn followed(&self, new: &Track) -> bool {
        self.id.is_some()
            && self.after.as_ref() == Some(&new.piece.key)
            && new
                .next
                .as_ref()
                .is_some_and(|(_, next)| *next == self.piece)
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Voice {
    id: SoundId,
    key: String,
    character: Option<String>,
    gain: f64,
    /// Whether it began at the beat the story is at.
    fresh: bool,
}

/// The state of the buses: a pure machine from commands to [`Op`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct Mixer {
    config: AudioBusConfig,
    last_id: u32,
    bgm: Option<Track>,
    bgs: BTreeMap<String, Track>,
    /// The sound effects that repeat.
    se: BTreeMap<String, Track>,
    voices: Vec<Voice>,
    events: Vec<AudioEvent>,
}

impl Mixer {
    /// A mixer with nothing playing. [`Mixer::buses`] sets an output up for it.
    pub fn new(config: AudioBusConfig) -> Self {
        Self {
            config,
            last_id: 0,
            bgm: None,
            bgs: BTreeMap::new(),
            se: BTreeMap::new(),
            voices: Vec::new(),
            events: Vec::new(),
        }
    }

    /// The settings in effect.
    pub fn config(&self) -> &AudioBusConfig {
        &self.config
    }

    /// Whether a voice line is playing.
    pub fn voice_playing(&self) -> bool {
        !self.voices.is_empty()
    }

    /// The voice lines that play, and whose they are.
    pub fn voices(&self) -> impl Iterator<Item = (SoundId, Option<&str>)> {
        let voices = self.voices.iter();
        voices.map(|voice| (voice.id, voice.character.as_deref()))
    }

    /// The gain of every bus, for a new output.
    pub fn buses(&self) -> Vec<Op> {
        BUSES.map(|bus| self.bus(bus, 0)).into()
    }

    /// Runs one command.
    pub fn run(&mut self, command: &AudioCommand) -> Vec<Op> {
        let mut ops = Vec::new();
        match command {
            AudioCommand::PlayBgm {
                key,
                path,
                fade_ms,
                volume,
                loop_start,
                loop_end,
                tone,
                next,
            } => {
                let start = loop_start.unwrap_or(0.0);
                let end = *loop_end;
                let repeat = Repeat::Loop { start, end };
                let piece = |key: &String, path: &Option<String>, repeat| Piece {
                    key: key.clone(),
                    path: path.clone(),
                    repeat,
                };
                let first = if next.is_some() { Repeat::Once } else { repeat };
                let mut track = Track::new(piece(key, path, first), *volume, *tone);
                let next = next.as_ref();
                track.next = next.map(|next| (None, piece(&next.key, &next.path, repeat)));
                let old = self.bgm.take();
                self.bgm = Some(self.play_track(Bus::Bgm, old, track, *fade_ms, &mut ops));
            }
            AudioCommand::StopBgm { fade_ms } => {
                stop_track(self.bgm.take(), *fade_ms, &mut ops);
            }
            AudioCommand::PlayBgs {
                id,
                key,
                path,
                fade_ms,
                volume,
                tone,
            } => {
                let track = Track::new(all_of(key, path), *volume, *tone);
                let old = self.bgs.remove(id);
                let track = self.play_track(Bus::Bgs, old, track, *fade_ms, &mut ops);
                self.bgs.insert(id.clone(), track);
            }
            AudioCommand::StopBgs { id, fade_ms } => match id {
                Some(id) => stop_track(self.bgs.remove(id), *fade_ms, &mut ops),
                None => stop_all(&mut self.bgs, *fade_ms, &mut ops),
            },
            AudioCommand::PlaySe {
                key,
                path,
                volume,
                rate,
                tone,
                repeat: Some(fade_ms),
            } => {
                let mut track = Track::new(all_of(key, path), *volume, *tone);
                track.rate = *rate;
                let old = self.se.remove(key);
                let track = self.play_track(Bus::Se, old, track, *fade_ms, &mut ops);
                self.se.insert(key.clone(), track);
            }
            AudioCommand::PlaySe {
                path,
                volume,
                rate,
                tone,
                ..
            } => {
                if let Some(path) = path {
                    ops.push(self.once(Bus::Se, path, *volume, *rate, *tone));
                }
            }
            AudioCommand::StopSe { key, fade_ms } => match key {
                Some(key) => stop_track(self.se.remove(key), *fade_ms, &mut ops),
                None => stop_all(&mut self.se, *fade_ms, &mut ops),
            },
            AudioCommand::PlayInterface { path } => {
                ops.push(self.once(Bus::Interface, path, 1.0, 1.0, Tone::default()));
            }
            AudioCommand::PlayVoice {
                key,
                path,
                character,
                gain,
            } => self.play_voice(key, path.as_deref(), character.as_deref(), *gain, &mut ops),
            AudioCommand::StopVoice { fade_ms } => self.stop_voice(*fade_ms, &mut ops),
            AudioCommand::StopAll { fade_ms } => {
                stop_track(self.bgm.take(), *fade_ms, &mut ops);
                stop_all(&mut self.bgs, *fade_ms, &mut ops);
                stop_all(&mut self.se, *fade_ms, &mut ops);
                self.stop_voice(*fade_ms, &mut ops);
            }
            AudioCommand::Advance => {
                if self.config.interrupt_voice {
                    self.stop_voice(VOICE_CUT_MS, &mut ops);
                }
                self.voices.iter_mut().for_each(|voice| voice.fresh = false);
            }
        }
        ops
    }

    /// Changes the settings; what plays follows at once.
    pub fn configure(&mut self, config: AudioBusConfig) -> Vec<Op> {
        let before = std::mem::replace(&mut self.config, config);
        let mut ops = Vec::new();
        for bus in BUSES {
            let ducked = self.voice_playing();
            if bus_gain(&before, bus, ducked) != bus_gain(&self.config, bus, ducked) {
                ops.push(self.bus(bus, SETTING_MS));
            }
        }
        for voice in &self.voices {
            let character = voice.character.as_deref();
            let gain = self.config.character(character);
            if gain != before.character(character) {
                ops.push(Op::Gain {
                    id: voice.id,
                    gain: voice.gain * gain,
                    ramp_ms: SETTING_MS,
                });
            }
        }
        ops
    }

    /// A sound came to its end, or could not be started. Sounds that were
    /// stopped need no report.
    pub fn finished(&mut self, id: SoundId) -> Vec<Op> {
        if let Some(at) = self.voices.iter().position(|voice| voice.id == id) {
            let key = self.voices.remove(at).key;
            self.events.push(AudioEvent::VoiceEnded { key });
            return match self.voice_playing() {
                true => Vec::new(),
                false => self.duck(UNDUCK_MS),
            };
        }
        let tracks = self.bgm.iter_mut().chain(self.bgs.values_mut());
        for track in tracks.chain(self.se.values_mut()) {
            if track.id == Some(id) {
                track.follow();
            } else if let Some((next, _)) = &mut track.next
                && *next == Some(id)
            {
                *next = None;
            }
        }
        Vec::new()
    }

    /// What happened since the last call.
    pub fn take_events(&mut self) -> Vec<AudioEvent> {
        std::mem::take(&mut self.events)
    }

    fn next_id(&mut self) -> SoundId {
        self.last_id += 1;
        SoundId(self.last_id)
    }

    /// Starts a sound that plays once, over the others.
    fn once(&mut self, bus: Bus, path: &str, gain: f64, rate: f64, tone: Tone) -> Op {
        Op::Start {
            id: self.next_id(),
            bus,
            path: path.to_owned(),
            gain,
            fade_ms: 0,
            rate,
            repeat: Repeat::Once,
            tone,
            after: None,
        }
    }

    /// Crossfades from `old` to `new`. A track that already plays goes on, and
    /// only its volume, its tone and what follows change.
    fn play_track(
        &mut self,
        bus: Bus,
        old: Option<Track>,
        mut new: Track,
        fade_ms: u32,
        ops: &mut Vec<Op>,
    ) -> Track {
        let mut queued = None;
        match old {
            Some(old) if old.followed(&new) => {
                change(&old, &new, old.id, fade_ms, ops);
                return Track {
                    volume: new.volume,
                    tone: new.tone,
                    ..old
                };
            }
            Some(old) if old.is(&new) => {
                new.id = old.id;
                change(&old, &new, old.id, fade_ms, ops);
                if let Some((Some(id), next)) = &old.next {
                    if new.next.as_ref().is_some_and(|(_, new)| new == next) {
                        change(&old, &new, Some(*id), fade_ms, ops);
                        queued = Some(*id);
                    } else {
                        ops.push(Op::Stop {
                            id: *id,
                            fade_ms: 0,
                        });
                    }
                }
                if let Some(id) = old.id
                    && old.piece.repeat != new.piece.repeat
                {
                    let repeat = new.piece.repeat;
                    ops.push(Op::Repeat { id, repeat });
                }
            }
            old => {
                stop_track(old, fade_ms, ops);
                new.id = self.start(bus, &new, &new.piece, fade_ms, None, ops);
            }
        }
        if let Some((_, next)) = &new.next {
            let fade_ms = if new.id.is_some() { 0 } else { fade_ms };
            let id = queued.or_else(|| self.start(bus, &new, next, fade_ms, new.id, ops));
            new.next = Some((id, next.clone()));
        }
        // Without a first piece the one that follows is on already.
        if new.id.is_none() {
            new.follow();
        }
        new
    }

    /// Starts a piece of `track`, if it has a file.
    fn start(
        &mut self,
        bus: Bus,
        track: &Track,
        piece: &Piece,
        fade_ms: u32,
        after: Option<SoundId>,
        ops: &mut Vec<Op>,
    ) -> Option<SoundId> {
        let path = piece.path.clone()?;
        let id = self.next_id();
        ops.push(Op::Start {
            id,
            bus,
            path,
            gain: track.volume,
            fade_ms,
            rate: track.rate,
            repeat: piece.repeat,
            tone: track.tone,
            after,
        });
        Some(id)
    }

    fn play_voice(
        &mut self,
        key: &str,
        path: Option<&str>,
        character: Option<&str>,
        gain: f64,
        ops: &mut Vec<Op>,
    ) {
        // Those who speak at the same beat are heard together.
        let ducked = self.voice_playing();
        self.voices.retain(|voice| {
            let stays = voice.fresh && voice.character.as_deref() != character;
            if !stays {
                ops.push(Op::Stop {
                    id: voice.id,
                    fade_ms: VOICE_CUT_MS,
                });
            }
            stays
        });
        let own = gain * self.config.character(character);
        let audible = own * amplitude(self.config.voice) * amplitude(self.config.master) > 0.0;
        match path {
            Some(path) if audible => {
                let id = self.next_id();
                ops.push(Op::Start {
                    id,
                    bus: Bus::Voice,
                    path: path.to_owned(),
                    gain: own,
                    fade_ms: 0,
                    rate: 1.0,
                    repeat: Repeat::Once,
                    tone: Tone::default(),
                    after: None,
                });
                self.voices.push(Voice {
                    id,
                    key: key.to_owned(),
                    character: character.map(str::to_owned),
                    gain,
                    fresh: true,
                });
                if !ducked {
                    ops.extend(self.duck(DUCK_MS));
                }
            }
            _ => {
                self.events.push(AudioEvent::VoiceEnded {
                    key: key.to_owned(),
                });
                if ducked && !self.voice_playing() {
                    ops.extend(self.duck(UNDUCK_MS));
                }
            }
        }
    }

    fn stop_voice(&mut self, fade_ms: u32, ops: &mut Vec<Op>) {
        if !self.voice_playing() {
            return;
        }
        for Voice { id, .. } in std::mem::take(&mut self.voices) {
            ops.push(Op::Stop { id, fade_ms });
        }
        ops.extend(self.duck(UNDUCK_MS));
    }

    /// Music and ambience, as loud as they are now that a voice plays or not.
    fn duck(&self, ramp_ms: u32) -> Vec<Op> {
        if self.config.duck() == 1.0 {
            return Vec::new();
        }
        vec![self.bus(Bus::Bgm, ramp_ms), self.bus(Bus::Bgs, ramp_ms)]
    }

    fn bus(&self, bus: Bus, ramp_ms: u32) -> Op {
        Op::Bus {
            bus,
            gain: bus_gain(&self.config, bus, self.voice_playing()),
            ramp_ms,
        }
    }
}

/// All of a file, again and again.
fn all_of(key: &str, path: &Option<String>) -> Piece {
    Piece {
        key: key.to_owned(),
        path: path.clone(),
        repeat: Repeat::Loop {
            start: 0.0,
            end: None,
        },
    }
}

/// Makes the sound `id` as loud and as dull as `new` is.
fn change(old: &Track, new: &Track, id: Option<SoundId>, ramp_ms: u32, ops: &mut Vec<Op>) {
    let Some(id) = id else {
        return;
    };
    if old.volume != new.volume {
        let gain = new.volume;
        ops.push(Op::Gain { id, gain, ramp_ms });
    }
    if old.tone != new.tone {
        let tone = new.tone;
        ops.push(Op::Tone { id, tone, ramp_ms });
    }
}

fn stop_track(track: Option<Track>, fade_ms: u32, ops: &mut Vec<Op>) {
    let Some(track) = track else {
        return;
    };
    // What follows first: it is not to start as the other one ends.
    let next = track.next.and_then(|(id, _)| id);
    for id in [next, track.id].into_iter().flatten() {
        ops.push(Op::Stop { id, fade_ms });
    }
}

fn stop_all(tracks: &mut BTreeMap<String, Track>, fade_ms: u32, ops: &mut Vec<Op>) {
    for track in std::mem::take(tracks).into_values() {
        stop_track(Some(track), fade_ms, ops);
    }
}

fn bus_gain(config: &AudioBusConfig, bus: Bus, ducked: bool) -> f64 {
    let duck = if ducked { config.duck() } else { 1.0 };
    match bus {
        Bus::Master => amplitude(config.master),
        Bus::Bgm => amplitude(config.bgm) * duck,
        Bus::Bgs => amplitude(config.bgs) * duck,
        Bus::Se => amplitude(config.se),
        Bus::Voice => amplitude(config.voice),
        Bus::Interface => amplitude(config.interface),
    }
}
