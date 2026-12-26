//! Hearing one sound by itself, with the controls of a player. It has a way to
//! the device of its own, so nothing of a game's mix changes with it.

use std::{io::Cursor, sync::Arc, time::Duration};

use kira::{
    AudioManager, AudioManagerSettings, Tween,
    backend::{Backend, cpal::CpalBackend},
    sound::{
        FromFileError, PlaybackState,
        static_sound::{StaticSoundData, StaticSoundHandle},
        streaming::{StreamingSoundData, StreamingSoundHandle},
    },
    track::MainTrackBuilder,
};

use crate::{
    engine::OutputError,
    line::Ramp,
    mixer::Repeat,
    native::{SoundFile, failed, region},
};

/// How a sound begins, pauses and ends, without a click.
const FADE_MS: u32 = 60;
/// From this near to its end a file is decoded as a whole, in seconds: who
/// seeks into the last page of an Ogg file is told a wrong place, and misses
/// its last moments then.
const LATE: f64 = 10.0;

/// Where a sound is that is heard by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// In seconds from the start of the file.
    pub position: f64,
    /// How long the file is.
    pub length: f64,
    /// It waits.
    pub paused: bool,
}

/// Plays one sound at a time.
pub struct Audition<B: Backend = CpalBackend> {
    manager: AudioManager<B>,
    volume: Arc<Ramp>,
    heard: Option<Heard>,
}

struct Heard {
    path: String,
    /// The file: another place of it is a stream of its own, which has nothing
    /// decoded yet that would be heard first.
    bytes: Arc<[u8]>,
    handle: Handle,
    length: f64,
    repeat: Repeat,
    paused: bool,
}

enum Handle {
    Streaming(StreamingSoundHandle<FromFileError>),
    Whole(StaticSoundHandle),
}

impl Handle {
    fn pause(&mut self, tween: Tween) {
        match self {
            Self::Streaming(handle) => handle.pause(tween),
            Self::Whole(handle) => handle.pause(tween),
        }
    }

    fn resume(&mut self, tween: Tween) {
        match self {
            Self::Streaming(handle) => handle.resume(tween),
            Self::Whole(handle) => handle.resume(tween),
        }
    }

    fn stop(&mut self, tween: Tween) {
        match self {
            Self::Streaming(handle) => handle.stop(tween),
            Self::Whole(handle) => handle.stop(tween),
        }
    }

    fn position(&self) -> f64 {
        match self {
            Self::Streaming(handle) => handle.position(),
            Self::Whole(handle) => handle.position(),
        }
    }

    /// Whether it goes on, or waits. What cannot be decoded any further is
    /// over.
    fn lasts(&mut self) -> bool {
        match self {
            Self::Streaming(handle) => match handle.pop_error() {
                Some(error) => {
                    log::warn!("a sound stopped early: {error}");
                    handle.stop(tween(0));
                    false
                }
                None => handle.state() != PlaybackState::Stopped,
            },
            Self::Whole(handle) => handle.state() != PlaybackState::Stopped,
        }
    }
}

impl Audition {
    /// Opens the default sound device. Fails when there is none.
    pub fn new() -> Result<Self, OutputError> {
        Self::with_backend(Default::default()).map_err(|error| {
            log::warn!("cannot open a sound device: {error}");
            OutputError::NoDevice
        })
    }
}

impl<B: Backend> Audition<B> {
    /// Plays on a kira backend of the caller's, such as one that records.
    pub fn with_backend(settings: B::Settings) -> Result<Self, B::Error> {
        let volume = Arc::new(Ramp::new(1.0));
        let manager = AudioManager::new(AudioManagerSettings {
            capacities: Default::default(),
            main_track_builder: MainTrackBuilder::new().with_built_effect(volume.effect(1.0)),
            internal_buffer_size: 128,
            backend_settings: settings,
        })?;
        Ok(Self {
            manager,
            volume,
            heard: None,
        })
    }

    /// The backend, for one that is driven by hand.
    pub fn backend_mut(&mut self) -> &mut B {
        self.manager.backend_mut()
    }

    /// Plays `file`, called `path`, from its start and in place of what is
    /// heard. Its length in seconds.
    pub fn play(
        &mut self,
        path: &str,
        file: SoundFile,
        repeat: Repeat,
    ) -> Result<f64, OutputError> {
        self.stop();
        let path = path.to_owned();
        let bytes: Arc<[u8]> = match file {
            SoundFile::Path(place) => match std::fs::read(place) {
                Ok(bytes) => bytes.into(),
                Err(source) => return Err(OutputError::Read { path, source }),
            },
            SoundFile::Bytes(bytes) => bytes,
        };
        let heard = self.begin(path, bytes, repeat, 0.0)?;
        let length = heard.length;
        self.heard = Some(heard);
        Ok(length)
    }

    fn begin(
        &mut self,
        path: String,
        bytes: Arc<[u8]>,
        repeat: Repeat,
        from: f64,
    ) -> Result<Heard, OutputError> {
        let data = StreamingSoundData::from_cursor(Cursor::new(Arc::clone(&bytes)));
        let data = data.map_err(|error| failed(&path, error))?;
        let length = data.duration().as_secs_f64();
        let part = region(&path, repeat, length);
        let again = match repeat {
            Repeat::Loop { start, .. } if part.is_some() => start,
            _ => 0.0,
        };
        let late = |place: f64| place > 0.0 && place > length - LATE;
        let handle = if late(from) || late(again) {
            let data = StaticSoundData::from_cursor(Cursor::new(Arc::clone(&bytes)));
            let data = data.map_err(|error| failed(&path, error))?;
            let data = data.loop_region(part).start_position(from);
            self.manager.play(data).map(Handle::Whole).ok()
        } else {
            let data = data.loop_region(part).start_position(from);
            self.manager.play(data).map(Handle::Streaming).ok()
        };
        let handle = handle.ok_or(OutputError::Busy)?;
        Ok(Heard {
            path,
            bytes,
            handle,
            length,
            repeat,
            paused: false,
        })
    }

    /// Ends what is heard.
    pub fn stop(&mut self) {
        if let Some(mut heard) = self.heard.take() {
            heard.handle.stop(tween(FADE_MS));
        }
    }

    /// Goes on somewhere else, or in another way, and waits if it does now.
    fn go_on(&mut self, from: f64, repeat: Repeat) {
        let Some(mut before) = self.heard.take() else {
            return;
        };
        before.handle.stop(tween(FADE_MS));
        match self.begin(before.path, before.bytes, repeat, from) {
            Ok(mut heard) => {
                if before.paused {
                    heard.handle.pause(tween(0));
                    heard.paused = true;
                }
                self.heard = Some(heard);
            }
            Err(error) => log::warn!("{error}"),
        }
    }

    /// Has it wait where it is.
    pub fn pause(&mut self) {
        if let Some(heard) = &mut self.heard {
            heard.handle.pause(tween(FADE_MS));
            heard.paused = true;
        }
    }

    /// Goes on from there.
    pub fn resume(&mut self) {
        if let Some(heard) = &mut self.heard {
            heard.handle.resume(tween(FADE_MS));
            heard.paused = false;
        }
    }

    /// Goes to a place of the file, in seconds.
    pub fn seek(&mut self, position: f64) {
        if let Some(heard) = &self.heard {
            let last = (heard.length - 0.01).max(0.0);
            self.go_on(position.clamp(0.0, last), heard.repeat);
        }
    }

    /// Has it repeat from now on, all of it or a part, or play to its end.
    pub fn set_repeat(&mut self, repeat: Repeat) {
        if let Some(heard) = &self.heard {
            self.go_on(heard.handle.position(), repeat);
        }
    }

    /// How loud it is, as an amplitude.
    pub fn set_volume(&self, gain: f64) {
        self.volume.set(gain, FADE_MS);
    }

    /// Where it is; `None` once it is over.
    pub fn place(&mut self) -> Option<Place> {
        let heard = self.heard.as_mut()?;
        if !heard.handle.lasts() {
            self.heard = None;
            return None;
        }
        Some(Place {
            position: heard.handle.position().min(heard.length),
            length: heard.length,
            paused: heard.paused,
        })
    }
}

fn tween(ms: u32) -> Tween {
    Tween {
        duration: Duration::from_millis(ms.into()),
        ..Tween::default()
    }
}
