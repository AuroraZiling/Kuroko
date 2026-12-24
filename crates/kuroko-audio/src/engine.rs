//! The mixer on an output.

use std::collections::VecDeque;

use kuroko_vm::AudioCommand;

use crate::{
    config::AudioBusConfig,
    mixer::{AudioEvent, Mixer, Op, SoundId},
};

/// Something that plays sounds.
pub trait Output {
    /// Runs one operation. A failed [`Op::Start`] leaves nothing playing.
    fn run(&mut self, op: &Op) -> Result<(), OutputError>;

    /// The sounds that came to their end since the last call.
    fn finished(&mut self) -> Vec<SoundId>;

    /// How loud a voice line is right now, from 0 for silence to 1 for as loud
    /// as it has been: how far the mouth of its speaker opens.
    fn level(&mut self, _id: SoundId) -> f64 {
        0.0
    }

    /// Makes the files that may play soon ready, and lets go of the others.
    fn preload(&mut self, _paths: &[String]) {}
}

/// Why a sound does not play.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OutputError {
    /// There is no sound device, or sound is off.
    #[error("there is no sound device")]
    NoDevice,
    /// The file is missing or cannot be read.
    #[error("cannot read `{path}`: {source}")]
    Read {
        /// The project-relative file.
        path: String,
        /// What went wrong.
        source: std::io::Error,
    },
    /// The file is no sound the backend knows.
    #[error("cannot decode `{path}`: {reason}")]
    Decode {
        /// The project-relative file.
        path: String,
        /// What the decoder says.
        reason: String,
    },
    /// Too many sounds play at once.
    #[error("too many sounds at once")]
    Busy,
}

/// An output without sound: every sound ends as it starts.
#[derive(Debug, Clone, Copy, Default)]
pub struct SilentOutput;

impl Output for SilentOutput {
    fn run(&mut self, op: &Op) -> Result<(), OutputError> {
        match op {
            Op::Start { .. } => Err(OutputError::NoDevice),
            _ => Ok(()),
        }
    }

    fn finished(&mut self) -> Vec<SoundId> {
        Vec::new()
    }
}

/// The audio of one game: a [`Mixer`] playing on an [`Output`].
pub struct Audio {
    mixer: Mixer,
    output: Box<dyn Output>,
}

impl std::fmt::Debug for Audio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Audio")
            .field("mixer", &self.mixer)
            .finish_non_exhaustive()
    }
}

impl Audio {
    /// Audio on `output`.
    pub fn new(output: impl Output + 'static, config: AudioBusConfig) -> Self {
        let mut audio = Self {
            mixer: Mixer::new(config),
            output: Box::new(output),
        };
        audio.apply(audio.mixer.buses());
        audio
    }

    /// Runs commands in order. Sounds that cannot play are logged and passed
    /// over.
    pub fn run<'a>(&mut self, commands: impl IntoIterator<Item = &'a AudioCommand>) {
        for command in commands {
            let ops = self.mixer.run(command);
            self.apply(ops);
        }
    }

    /// Changes the settings; what plays follows at once.
    pub fn configure(&mut self, config: AudioBusConfig) {
        let ops = self.mixer.configure(config);
        self.apply(ops);
    }

    /// Makes the files of the next beats ready: exactly these, so hosts name
    /// all of them each time.
    pub fn preload(&mut self, paths: &[String]) {
        self.output.preload(paths);
    }

    /// Notices the sounds that ended, and says what happened since the last
    /// call. Hosts call it a few times a second while a voice plays.
    pub fn poll(&mut self) -> Vec<AudioEvent> {
        for id in self.output.finished() {
            let ops = self.mixer.finished(id);
            self.apply(ops);
        }
        self.mixer.take_events()
    }

    /// Whether a voice line is playing.
    pub fn voice_playing(&self) -> bool {
        self.mixer.voice_playing()
    }

    /// How far the mouths of the characters whose voices play are open, from 0
    /// to 1, by their ids.
    pub fn mouths(&mut self) -> Vec<(String, f64)> {
        let voices = self.mixer.voices();
        let output = &mut self.output;
        let mouth = |(id, character): (SoundId, Option<&str>)| {
            Some((character?.to_owned(), output.level(id)))
        };
        voices.filter_map(mouth).collect()
    }

    fn apply(&mut self, ops: Vec<Op>) {
        let mut ops = VecDeque::from(ops);
        while let Some(op) = ops.pop_front() {
            let Err(error) = self.output.run(&op) else {
                continue;
            };
            match error {
                OutputError::NoDevice => log::debug!("{op:?} is silent: {error}"),
                _ => log::warn!("{error}"),
            }
            if let Op::Start { id, .. } = op {
                ops.extend(self.mixer.finished(id));
            }
        }
    }
}
