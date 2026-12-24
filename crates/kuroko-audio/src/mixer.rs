//! The bus state machine.

use std::collections::BTreeMap;

use kuroko_vm::AudioCommand;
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

/// Music or an ambient loop.
#[derive(Debug, Clone, PartialEq)]
struct Track {
    /// `None` when there is no file, or it could not be played.
    id: Option<SoundId>,
    key: String,
    path: Option<String>,
    volume: f64,
    repeat: Repeat,
}

#[derive(Debug, Clone, PartialEq)]
struct Voice {
    id: SoundId,
    key: String,
    character: Option<String>,
    gain: f64,
}

/// The state of the buses: a pure machine from commands to [`Op`]s.
#[derive(Debug, Clone, PartialEq)]
pub struct Mixer {
    config: AudioBusConfig,
    last_id: u32,
    bgm: Option<Track>,
    bgs: BTreeMap<String, Track>,
    voice: Option<Voice>,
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
            voice: None,
            events: Vec::new(),
        }
    }

    /// The settings in effect.
    pub fn config(&self) -> &AudioBusConfig {
        &self.config
    }

    /// Whether a voice line is playing.
    pub fn voice_playing(&self) -> bool {
        self.voice.is_some()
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
            } => {
                let start = loop_start.unwrap_or(0.0);
                let end = *loop_end;
                let track = self.track(key, path, *volume, Repeat::Loop { start, end });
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
            } => {
                let repeat = Repeat::Loop {
                    start: 0.0,
                    end: None,
                };
                let track = self.track(key, path, *volume, repeat);
                let old = self.bgs.remove(id);
                let track = self.play_track(Bus::Bgs, old, track, *fade_ms, &mut ops);
                self.bgs.insert(id.clone(), track);
            }
            AudioCommand::StopBgs { id, fade_ms } => match id {
                Some(id) => stop_track(self.bgs.remove(id), *fade_ms, &mut ops),
                None => self.stop_all_bgs(*fade_ms, &mut ops),
            },
            AudioCommand::PlaySe {
                path, volume, rate, ..
            } => {
                if let Some(path) = path {
                    ops.push(self.once(Bus::Se, path, *volume, *rate));
                }
            }
            AudioCommand::PlayInterface { path } => {
                ops.push(self.once(Bus::Interface, path, 1.0, 1.0));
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
                self.stop_all_bgs(*fade_ms, &mut ops);
                self.stop_voice(*fade_ms, &mut ops);
            }
            AudioCommand::Advance => {
                if self.config.interrupt_voice {
                    self.stop_voice(VOICE_CUT_MS, &mut ops);
                }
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
        if let Some(voice) = &self.voice {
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
        if self.voice.as_ref().is_some_and(|voice| voice.id == id) {
            let voice = self.voice.take();
            let ended = voice.map(|voice| AudioEvent::VoiceEnded { key: voice.key });
            self.events.extend(ended);
            return self.duck(UNDUCK_MS);
        }
        let tracks = self.bgm.iter_mut().chain(self.bgs.values_mut());
        for track in tracks.filter(|track| track.id == Some(id)) {
            track.id = None;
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
    fn once(&mut self, bus: Bus, path: &str, gain: f64, rate: f64) -> Op {
        Op::Start {
            id: self.next_id(),
            bus,
            path: path.to_owned(),
            gain,
            fade_ms: 0,
            rate,
            repeat: Repeat::Once,
        }
    }

    fn track(&self, key: &str, path: &Option<String>, volume: f64, repeat: Repeat) -> Track {
        Track {
            id: None,
            key: key.to_owned(),
            path: path.clone(),
            volume,
            repeat,
        }
    }

    /// Crossfades from `old` to `new`. A track that already plays goes on, and
    /// only its volume changes.
    fn play_track(
        &mut self,
        bus: Bus,
        old: Option<Track>,
        mut new: Track,
        fade_ms: u32,
        ops: &mut Vec<Op>,
    ) -> Track {
        if let Some(old) = &old
            && let Some(id) = old.id
            && (&old.key, &old.path, old.repeat) == (&new.key, &new.path, new.repeat)
        {
            new.id = Some(id);
            if old.volume != new.volume {
                ops.push(Op::Gain {
                    id,
                    gain: new.volume,
                    ramp_ms: fade_ms,
                });
            }
            return new;
        }
        stop_track(old, fade_ms, ops);
        if let Some(path) = &new.path {
            let id = self.next_id();
            new.id = Some(id);
            ops.push(Op::Start {
                id,
                bus,
                path: path.clone(),
                gain: new.volume,
                fade_ms,
                rate: 1.0,
                repeat: new.repeat,
            });
        }
        new
    }

    fn stop_all_bgs(&mut self, fade_ms: u32, ops: &mut Vec<Op>) {
        for track in std::mem::take(&mut self.bgs).into_values() {
            stop_track(Some(track), fade_ms, ops);
        }
    }

    fn play_voice(
        &mut self,
        key: &str,
        path: Option<&str>,
        character: Option<&str>,
        gain: f64,
        ops: &mut Vec<Op>,
    ) {
        let old = self.voice.take();
        let ducked = old.is_some();
        if let Some(old) = old {
            ops.push(Op::Stop {
                id: old.id,
                fade_ms: VOICE_CUT_MS,
            });
        }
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
                });
                self.voice = Some(Voice {
                    id,
                    key: key.to_owned(),
                    character: character.map(str::to_owned),
                    gain,
                });
                if !ducked {
                    ops.extend(self.duck(DUCK_MS));
                }
            }
            _ => {
                self.events.push(AudioEvent::VoiceEnded {
                    key: key.to_owned(),
                });
                if ducked {
                    ops.extend(self.duck(UNDUCK_MS));
                }
            }
        }
    }

    fn stop_voice(&mut self, fade_ms: u32, ops: &mut Vec<Op>) {
        if let Some(voice) = self.voice.take() {
            ops.push(Op::Stop {
                id: voice.id,
                fade_ms,
            });
            ops.extend(self.duck(UNDUCK_MS));
        }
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

fn stop_track(track: Option<Track>, fade_ms: u32, ops: &mut Vec<Op>) {
    if let Some(id) = track.and_then(|track| track.id) {
        ops.push(Op::Stop { id, fade_ms });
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
