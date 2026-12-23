//! Hearing a sound of the game by itself, out of the list it is in.

use std::{path::PathBuf, time::Duration};

use kuroko_audio::{Audio, AudioBusConfig, AudioCommand, NativeOutput, folder, length};
use nsh_core::prelude::*;

/// How often the end of a sound is looked for.
const POLL: Duration = Duration::from_millis(60);
/// How a sound that is cut off fades, in milliseconds.
const FADE_MS: u32 = 80;

/// Plays the sounds of a game, one at a time.
#[class]
pub struct StudioListener {
    root: PathBuf,
    /// Opened with the first sound: the device is not Studio's before that.
    audio: Option<Audio>,
    /// Counts what was played, to tell one from the next.
    turn: u32,
}

#[class]
impl StudioListener {
    /// A listener to the game in `folder`.
    pub fn new(folder: String) -> StudioListener {
        StudioListener {
            root: PathBuf::from(folder),
            audio: None,
            turn: 0,
        }
    }

    /// Plays `file`, of the game, in place of what is heard. Resolves when it
    /// is over: `true` at its end, `false` when it was stopped or another came.
    pub async fn hear(this: Instance<Self>, file: String) -> Result<bool, String> {
        let turn = this.with_mut(|listener| listener.start(&file))?;
        loop {
            timer(POLL).await;
            let playing = this.with_mut(|listener| {
                let audio = listener.audio.as_mut().filter(|_| listener.turn == turn)?;
                audio.poll();
                Some(audio.voice_playing())
            });
            match playing {
                Some(true) => {}
                Some(false) => return Ok(true),
                None => return Ok(false),
            }
        }
    }

    /// Ends what is heard.
    pub fn stop(&mut self) {
        self.turn += 1;
        if let Some(audio) = &mut self.audio {
            audio.run([&AudioCommand::StopVoice { fade_ms: FADE_MS }]);
        }
    }

    /// How long `file` is, in seconds; `null` when it does not say.
    pub async fn length(this: Instance<Self>, file: String) -> Option<f64> {
        let path = this.with(|listener| listener.root.join(file));
        let length = blocking(move || length(&path)).await;
        length.ok().flatten().map(|length| length.as_secs_f64())
    }
}

/// For Rust.
impl StudioListener {
    fn start(&mut self, file: &str) -> Result<u32, String> {
        self.turn += 1;
        let audio = match &mut self.audio {
            Some(audio) => audio,
            empty => {
                let output = NativeOutput::new(folder(&self.root));
                let output = output.map_err(|error| error.to_string())?;
                empty.insert(Audio::new(output, AudioBusConfig::default()))
            }
        };
        // A voice is played once, and cuts off the one before.
        audio.run([&AudioCommand::PlayVoice {
            key: file.to_owned(),
            path: Some(file.to_owned()),
            character: None,
            gain: 1.0,
        }]);
        match audio.voice_playing() {
            true => Ok(self.turn),
            false => Err(format!("`{file}` is no sound that can be played")),
        }
    }
}
