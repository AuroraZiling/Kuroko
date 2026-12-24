//! Playing through kira.

use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use kira::{
    AudioManager, AudioManagerSettings, Frame, StartTime, Tween,
    backend::{Backend, cpal::CpalBackend},
    effect::Effect,
    info::Info,
    sound::{
        FromFileError, PlaybackState, Region,
        static_sound::{StaticSoundData, StaticSoundHandle},
        streaming::{StreamingSoundData, StreamingSoundHandle},
    },
    track::{MainTrackBuilder, TrackBuilder, TrackHandle},
};

use crate::{
    ahead::Ahead,
    engine::{Output, OutputError},
    mixer::{Bus, Op, Repeat, SoundId},
};

/// How many decoded sound effects are kept.
const CACHED_EFFECTS: usize = 64;

/// Where the bytes of a sound are.
#[derive(Debug, Clone)]
pub enum SoundFile {
    /// A file, read when it starts and closed again: Windows moves no folder
    /// with an open file in it, and music would keep a game from its update.
    Path(PathBuf),
    /// A file already in memory.
    Bytes(Arc<[u8]>),
}

/// How long the sound in the file `path` is; `None` for what is no sound, or
/// does not say.
pub fn length(path: &Path) -> Option<Duration> {
    let data = StreamingSoundData::from_file(path).ok()?;
    let length = data.duration();
    (!length.is_zero()).then_some(length)
}

/// Finds the sound at a project-relative path, from any thread.
pub type SoundSource = Box<dyn Fn(&str) -> std::io::Result<SoundFile> + Send + Sync>;

/// The sounds of the project in the folder `root`.
pub fn folder(root: impl Into<PathBuf>) -> SoundSource {
    let root = root.into();
    Box::new(move |path| Ok(SoundFile::Path(root.join(path))))
}

/// Plays through the system's sound device.
///
/// Music, ambience and voices are decoded while they play, and loops are exact
/// to the sample. Sound effects are decoded once and kept.
pub struct NativeOutput<B: Backend = CpalBackend> {
    manager: AudioManager<B>,
    master: Arc<Ramp>,
    buses: HashMap<Bus, Line>,
    sounds: HashMap<SoundId, Sound>,
    effects: HashMap<String, StaticSoundData>,
    files: Ahead,
}

impl<B: Backend> std::fmt::Debug for NativeOutput<B> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NativeOutput")
            .field("sounds", &self.sounds.len())
            .finish_non_exhaustive()
    }
}

/// A mixer track with a gain of its own.
struct Line {
    track: TrackHandle,
    ramp: Arc<Ramp>,
}

struct Sound {
    /// Dropping it ends the sound.
    line: Line,
    handle: Handle,
    /// Whether it was told to stop: its end is no news.
    stopping: bool,
}

enum Handle {
    Static(StaticSoundHandle),
    Streaming(StreamingSoundHandle<FromFileError>),
}

impl NativeOutput {
    /// Opens the default sound device. Fails when there is none.
    pub fn new(source: SoundSource) -> Result<Self, OutputError> {
        Self::with_backend(source, Default::default()).map_err(|error| {
            log::warn!("cannot open a sound device: {error}");
            OutputError::NoDevice
        })
    }
}

impl<B: Backend> NativeOutput<B> {
    /// Plays on a kira backend of the caller's, such as one that records.
    pub fn with_backend(source: SoundSource, settings: B::Settings) -> Result<Self, B::Error> {
        let master = Arc::new(Ramp::new(1.0));
        let mut manager = AudioManager::new(AudioManagerSettings {
            capacities: Default::default(),
            main_track_builder: MainTrackBuilder::new().with_built_effect(master.effect(1.0)),
            internal_buffer_size: 128,
            backend_settings: settings,
        })?;
        let mut buses = HashMap::new();
        for bus in [Bus::Bgm, Bus::Bgs, Bus::Se, Bus::Voice, Bus::Interface] {
            let ramp = Arc::new(Ramp::new(1.0));
            let builder = TrackBuilder::new().with_built_effect(ramp.effect(1.0));
            // So few tracks are well within the capacity of a new manager.
            if let Ok(track) = manager.add_sub_track(builder) {
                buses.insert(bus, Line { track, ramp });
            }
        }
        Ok(Self {
            manager,
            master,
            buses,
            sounds: HashMap::new(),
            effects: HashMap::new(),
            files: Ahead::new(source),
        })
    }

    /// The backend, for one that is driven by hand.
    pub fn backend_mut(&mut self) -> &mut B {
        self.manager.backend_mut()
    }

    fn start(
        &mut self,
        bus: Bus,
        path: &str,
        rate: f64,
        repeat: Repeat,
        (gain, fade_ms): (f64, u32),
    ) -> Result<Sound, OutputError> {
        let data = match bus {
            Bus::Se | Bus::Interface => Data::Static(self.effect(path)?.playback_rate(rate)),
            _ => Data::Streaming(self.stream(path, repeat)?.playback_rate(rate)),
        };
        let line = self.buses.get_mut(&bus).ok_or(OutputError::Busy)?;
        let ramp = Arc::new(Ramp::new(gain));
        let from = if fade_ms == 0 { gain } else { 0.0 };
        ramp.set(gain, fade_ms);
        let builder = TrackBuilder::new().with_built_effect(ramp.effect(from));
        let mut track = line
            .track
            .add_sub_track(builder)
            .map_err(|_| OutputError::Busy)?;
        let handle = match data {
            Data::Static(data) => track.play(data).map(Handle::Static).ok(),
            Data::Streaming(data) => track.play(data).map(Handle::Streaming).ok(),
        };
        Ok(Sound {
            line: Line { track, ramp },
            handle: handle.ok_or(OutputError::Busy)?,
            stopping: false,
        })
    }

    fn open(&self, path: &str) -> Result<SoundFile, OutputError> {
        self.files.open(path).map_err(|source| OutputError::Read {
            path: path.to_owned(),
            source,
        })
    }

    fn effect(&mut self, path: &str) -> Result<StaticSoundData, OutputError> {
        if let Some(data) = self.effects.get(path) {
            return Ok(data.clone());
        }
        let data = match self.open(path)? {
            SoundFile::Path(file) => StaticSoundData::from_file(file),
            SoundFile::Bytes(bytes) => StaticSoundData::from_cursor(Cursor::new(bytes)),
        };
        let data = data.map_err(|error| failed(path, error))?;
        if self.effects.len() >= CACHED_EFFECTS {
            self.effects.clear();
        }
        self.effects.insert(path.to_owned(), data.clone());
        Ok(data)
    }

    fn stream(
        &self,
        path: &str,
        repeat: Repeat,
    ) -> Result<StreamingSoundData<FromFileError>, OutputError> {
        let data = match self.open(path)? {
            SoundFile::Path(file) => std::fs::read(file)
                .map_err(FromFileError::from)
                .and_then(|bytes| StreamingSoundData::from_cursor(Cursor::new(bytes))),
            SoundFile::Bytes(bytes) => StreamingSoundData::from_cursor(Cursor::new(bytes)),
        };
        let data = data.map_err(|error| failed(path, error))?;
        let Repeat::Loop { start, end } = repeat else {
            return Ok(data);
        };
        let length = data.duration().as_secs_f64();
        let end = end.filter(|end| *end < length);
        let region = if start >= end.unwrap_or(length) {
            log::warn!("the loop of `{path}` starts after its end, so all of it repeats");
            Region::from(..)
        } else {
            match end {
                Some(end) => Region::from(start..end),
                None => Region::from(start..),
            }
        };
        Ok(data.loop_region(region))
    }
}

impl<B: Backend> Output for NativeOutput<B> {
    fn preload(&mut self, paths: &[String]) {
        self.files.read(paths);
    }

    fn run(&mut self, op: &Op) -> Result<(), OutputError> {
        match op {
            Op::Start {
                id,
                bus,
                path,
                gain,
                fade_ms,
                rate,
                repeat,
            } => {
                let sound = self.start(*bus, path, *rate, *repeat, (*gain, *fade_ms))?;
                self.sounds.insert(*id, sound);
            }
            Op::Stop { id, fade_ms } => {
                if let Some(sound) = self.sounds.get_mut(id) {
                    sound.stopping = true;
                    sound.line.ramp.set(0.0, *fade_ms);
                    sound.handle.stop_after(*fade_ms);
                }
            }
            Op::Gain { id, gain, ramp_ms } => {
                if let Some(sound) = self.sounds.get(id) {
                    sound.line.ramp.set(*gain, *ramp_ms);
                }
            }
            Op::Bus { bus, gain, ramp_ms } => {
                let ramp = match self.buses.get(bus) {
                    Some(line) => &line.ramp,
                    None => &self.master,
                };
                ramp.set(*gain, *ramp_ms);
            }
        }
        Ok(())
    }

    fn finished(&mut self) -> Vec<SoundId> {
        let mut finished = Vec::new();
        self.sounds.retain(|id, sound| {
            let playing = sound.handle.is_playing();
            if !playing && !sound.stopping {
                finished.push(*id);
            }
            playing
        });
        finished.sort_unstable();
        finished
    }
}

enum Data {
    Static(StaticSoundData),
    Streaming(StreamingSoundData<FromFileError>),
}

impl Handle {
    fn is_playing(&mut self) -> bool {
        let state = match self {
            Self::Static(handle) => handle.state(),
            Self::Streaming(handle) => {
                if let Some(error) = handle.pop_error() {
                    log::warn!("a sound stopped early: {error}");
                }
                handle.state()
            }
        };
        state != PlaybackState::Stopped
    }

    /// Ends the sound once its line has faded.
    fn stop_after(&mut self, fade_ms: u32) {
        let tween = Tween {
            start_time: StartTime::Delayed(Duration::from_millis(fade_ms.into())),
            duration: Duration::ZERO,
            ..Tween::default()
        };
        match self {
            Self::Static(handle) => handle.stop(tween),
            Self::Streaming(handle) => handle.stop(tween),
        }
    }
}

fn failed(path: &str, error: FromFileError) -> OutputError {
    let path = path.to_owned();
    match error {
        FromFileError::IoError(source) => OutputError::Read { path, source },
        error => OutputError::Decode {
            path,
            reason: error.to_string(),
        },
    }
}

/// A gain on its way to a target, set from one thread and followed by another.
///
/// Kira ramps volumes in decibels, which leaves a hole in the middle of a
/// crossfade. This ramps the amplitude, as Web Audio does.
struct Ramp {
    /// The target's `f32` bits, then the milliseconds to get there.
    goal: AtomicU64,
}

impl Ramp {
    fn new(gain: f64) -> Self {
        let ramp = Self {
            goal: AtomicU64::new(0),
        };
        ramp.set(gain, 0);
        ramp
    }

    fn set(&self, gain: f64, ramp_ms: u32) {
        let gain = u64::from((gain as f32).to_bits());
        let goal = gain << 32 | u64::from(ramp_ms);
        self.goal.store(goal, Ordering::Release);
    }

    fn goal(&self) -> (u64, f32, u32) {
        let goal = self.goal.load(Ordering::Acquire);
        (goal, f32::from_bits((goal >> 32) as u32), goal as u32)
    }

    /// The follower, at `gain` now.
    fn effect(self: &Arc<Self>, gain: f64) -> Box<dyn Effect> {
        Box::new(Follower {
            ramp: Arc::clone(self),
            followed: None,
            gain: gain as f32,
            target: gain as f32,
            left: 0.0,
        })
    }
}

/// The audio thread's end of a [`Ramp`].
struct Follower {
    ramp: Arc<Ramp>,
    followed: Option<u64>,
    gain: f32,
    target: f32,
    /// Seconds until the target is reached.
    left: f64,
}

impl Effect for Follower {
    fn on_start_processing(&mut self) {
        let (goal, target, ramp_ms) = self.ramp.goal();
        if self.followed != Some(goal) {
            self.followed = Some(goal);
            self.target = target;
            self.left = f64::from(ramp_ms) / 1000.0;
        }
    }

    fn process(&mut self, input: &mut [Frame], dt: f64, _: &Info) {
        for frame in input {
            if self.left > dt {
                self.gain += (self.target - self.gain) * (dt / self.left) as f32;
                self.left -= dt;
            } else {
                self.gain = self.target;
                self.left = 0.0;
            }
            *frame *= self.gain;
        }
    }
}
