//! Playing through kira.

use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use kira::{
    AudioManager, AudioManagerSettings, StartTime, Tween,
    backend::{Backend, cpal::CpalBackend},
    sound::{
        FromFileError, PlaybackState, Region, SoundData as _,
        static_sound::{StaticSoundData, StaticSoundHandle},
        streaming::{StreamingSoundData, StreamingSoundHandle},
    },
    track::{MainTrackBuilder, TrackBuilder, TrackHandle},
};

use crate::{
    ahead::Ahead,
    chain::{Chain, Queue},
    engine::{Output, OutputError},
    line::{Meter, Ramp, Shape},
    mixer::{Bus, Op, Repeat, SoundId},
};
use kuroko_vm::Tone;

/// How far music is decoded ahead at most, in seconds: 16384 frames of a file
/// with 8000 a second.
const DECODED_AHEAD: f64 = 2.1;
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

/// The track of a sound, and of the one that follows it.
struct Way {
    /// Dropping it ends the sound.
    _track: TrackHandle,
    ramp: Arc<Ramp>,
    shape: Arc<Shape>,
    /// How loud a voice is.
    meter: Option<Arc<Meter>>,
    /// What follows the music.
    queue: Option<Queue>,
}

struct Sound {
    way: Arc<Way>,
    handle: Handle,
    path: String,
    /// How long the file is, in seconds.
    length: f64,
    /// Whether it was told to stop: its end is no news.
    stopping: bool,
    /// Whether it was to follow another one on its way.
    waiting: bool,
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
        tone: Tone,
        (gain, fade_ms): (f64, u32),
    ) -> Result<Sound, OutputError> {
        let data = match bus {
            Bus::Se | Bus::Interface => {
                let data = self.effect(path)?.playback_rate(rate);
                let length = data.duration().as_secs_f64();
                Data::Static(data.loop_region(region(path, repeat, length)))
            }
            _ => Data::Streaming(self.stream(path, repeat)?.playback_rate(rate)),
        };
        let length = match &data {
            Data::Static(data) => data.duration().as_secs_f64(),
            Data::Streaming(data) => data.duration().as_secs_f64(),
        };
        let line = self.buses.get_mut(&bus).ok_or(OutputError::Busy)?;
        let ramp = Arc::new(Ramp::new(gain));
        let from = if fade_ms == 0 { gain } else { 0.0 };
        ramp.set(gain, fade_ms);
        let shape = Arc::new(Shape::new(tone));
        let meter = (bus == Bus::Voice).then(Arc::<Meter>::default);
        let mut builder = TrackBuilder::new();
        if let Some(meter) = &meter {
            builder = builder.with_built_effect(meter.effect());
        }
        let builder = builder
            .with_built_effect(shape.effect())
            .with_built_effect(ramp.effect(from));
        let track = line.track.add_sub_track(builder);
        let mut track = track.map_err(|_| OutputError::Busy)?;
        let queue = (bus == Bus::Bgm).then(Queue::default);
        let handle = match (data, &queue) {
            (Data::Static(data), _) => track.play(data).map(Handle::Static).ok(),
            (Data::Streaming(data), None) => track.play(data).map(Handle::Streaming).ok(),
            (Data::Streaming(data), Some(queue)) => {
                let chain = Chain::new(data, queue.clone());
                track.play(chain).map(Handle::Streaming).ok()
            }
        };
        let way = Way {
            _track: track,
            ramp,
            shape,
            meter,
            queue,
        };
        Ok(Sound {
            way: Arc::new(way),
            handle: handle.ok_or(OutputError::Busy)?,
            path: path.to_owned(),
            length,
            stopping: false,
            waiting: false,
        })
    }

    /// Has a piece wait on the way of the one before it. Nothing, if that one
    /// is not under way any more.
    fn follow(
        &self,
        before: SoundId,
        path: &str,
        rate: f64,
        repeat: Repeat,
    ) -> Result<Option<Sound>, OutputError> {
        let Some(before) = self.sounds.get(&before) else {
            return Ok(None);
        };
        let Some(queue) = &before.way.queue else {
            return Ok(None);
        };
        let data = self.stream(path, repeat)?.playback_rate(rate);
        let length = data.duration().as_secs_f64();
        let (next, handle) = data.into_sound().map_err(|error| failed(path, error))?;
        if queue.put(next).is_err() {
            // It ended just now.
            return Ok(None);
        }
        Ok(Some(Sound {
            way: Arc::clone(&before.way),
            handle: Handle::Streaming(handle),
            path: path.to_owned(),
            length,
            stopping: false,
            waiting: true,
        }))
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
        let length = data.duration().as_secs_f64();
        Ok(data.loop_region(region(path, repeat, length)))
    }
}

/// The part of a sound of `length` seconds that repeats.
pub(crate) fn region(path: &str, repeat: Repeat, length: f64) -> Option<Region> {
    let Repeat::Loop { start, end } = repeat else {
        return None;
    };
    let end = end.filter(|end| *end < length);
    Some(if start >= end.unwrap_or(length) {
        log::warn!("the loop of `{path}` starts after its end, so all of it repeats");
        Region::from(..)
    } else {
        match end {
            Some(end) => Region::from(start..end),
            None => Region::from(start..),
        }
    })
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
                tone,
                after,
            } => {
                let waits = match after {
                    Some(before) => self.follow(*before, path, *rate, *repeat)?,
                    None => None,
                };
                let sound = match waits {
                    Some(sound) => sound,
                    None => self.start(*bus, path, *rate, *repeat, *tone, (*gain, *fade_ms))?,
                };
                self.sounds.insert(*id, sound);
            }
            Op::Stop { id, fade_ms } => {
                let Some(sound) = self.sounds.get_mut(id) else {
                    return Ok(());
                };
                let queue = sound.way.queue.as_ref().filter(|_| sound.waiting);
                if queue.is_some_and(Queue::clear) {
                    // The one before it goes on alone.
                    self.sounds.remove(id);
                    return Ok(());
                }
                sound.stopping = true;
                sound.way.ramp.set(0.0, *fade_ms);
                sound.handle.stop_after(*fade_ms);
            }
            Op::Gain { id, gain, ramp_ms } => {
                if let Some(sound) = self.sounds.get(id) {
                    sound.way.ramp.set(*gain, *ramp_ms);
                }
            }
            Op::Tone { id, tone, ramp_ms } => {
                if let Some(sound) = self.sounds.get(id) {
                    sound.way.shape.set(*tone, *ramp_ms);
                }
            }
            Op::Repeat { id, repeat } => {
                let Some(sound) = self.sounds.get_mut(id) else {
                    return Ok(());
                };
                let region = region(&sound.path, *repeat, sound.length);
                let late = sound.handle.is_decoded(sound.length);
                sound.handle.repeat(region.filter(|_| !late));
                if let Some(region) = region
                    && late
                {
                    // Its loop is a sound of its own, after its end.
                    let path = sound.path.clone();
                    let again = self.stream(&path, *repeat)?.start_position(region.start);
                    let again = again.into_sound().map_err(|error| failed(&path, error))?;
                    if let Some(sound) = self.sounds.get_mut(id)
                        && let Some(queue) = &sound.way.queue
                        && queue.put(again.0).is_ok()
                    {
                        sound.handle = Handle::Streaming(again.1);
                    }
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
            if let Some(queue) = &sound.way.queue {
                queue.tidy();
            }
            let playing = sound.handle.is_playing();
            if !playing && !sound.stopping {
                finished.push(*id);
            }
            playing
        });
        finished.sort_unstable();
        finished
    }

    fn level(&mut self, id: SoundId) -> f64 {
        let sound = self.sounds.get(&id).filter(|sound| !sound.stopping);
        let meter = sound.and_then(|sound| sound.way.meter.as_ref());
        meter.map_or(0.0, |meter| meter.level())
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

    /// Whether a sound of `length` seconds may be decoded to its end already.
    /// Then nothing comes of making it repeat.
    fn is_decoded(&self, length: f64) -> bool {
        match self {
            Self::Static(_) => false,
            Self::Streaming(handle) => length - handle.position() < DECODED_AHEAD,
        }
    }

    /// Changes the part that repeats.
    fn repeat(&mut self, region: Option<Region>) {
        match self {
            Self::Static(handle) => handle.set_loop_region(region),
            Self::Streaming(handle) => handle.set_loop_region(region),
        }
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

pub(crate) fn failed(path: &str, error: FromFileError) -> OutputError {
    let path = path.to_owned();
    match error {
        FromFileError::IoError(source) => OutputError::Read { path, source },
        error => OutputError::Decode {
            path,
            reason: error.to_string(),
        },
    }
}
