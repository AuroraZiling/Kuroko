//! Hearing a sound of the game by itself, with the controls of a player.

use std::{path::PathBuf, time::Duration};

use kuroko_audio::{Audition, Repeat, SoundFile, length};
use nsh_core::{JsonValue, prelude::*};
use serde_json::json;

/// How often the end of a sound is looked for.
const POLL: Duration = Duration::from_millis(60);

/// Plays the sounds of a game, one at a time.
#[class]
pub struct StudioListener {
    root: PathBuf,
    /// Opened with the first sound: the device is not Studio's before that.
    audition: Option<Audition>,
    gain: f64,
    /// Counts what was played, to tell one from the next.
    turn: u32,
}

#[class]
impl StudioListener {
    /// A listener to the game in `folder`.
    pub fn new(folder: String) -> StudioListener {
        StudioListener {
            root: PathBuf::from(folder),
            audition: None,
            gain: 1.0,
            turn: 0,
        }
    }

    /// Plays `file`, of the game, in place of what is heard: over and over
    /// where it `repeats`, from `start` to `end`, in seconds, after what is
    /// before that. Resolves when it is over: `true` at its end, `false` when
    /// it was stopped or another came.
    pub async fn hear(
        this: Instance<Self>,
        file: String,
        repeats: bool,
        start: Option<f64>,
        end: Option<f64>,
    ) -> Result<bool, String> {
        let repeat = repeating(repeats, start, end);
        let turn = this.with_mut(|listener| listener.start(&file, repeat))?;
        loop {
            timer(POLL).await;
            let playing = this.with_mut(|listener| {
                let same = listener.turn == turn;
                let audition = listener.audition.as_mut().filter(|_| same)?;
                Some(audition.place().is_some())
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
        if let Some(audition) = &mut self.audition {
            audition.stop();
        }
    }

    /// Has it wait where it is, or go on from there.
    pub fn pause(&mut self, paused: bool) {
        if let Some(audition) = &mut self.audition {
            match paused {
                true => audition.pause(),
                false => audition.resume(),
            }
        }
    }

    /// Goes to a place of the file, in seconds.
    pub fn seek(&mut self, position: f64) {
        if let Some(audition) = &mut self.audition {
            audition.seek(position);
        }
    }

    /// Has it repeat from now on, or play to its end.
    pub fn repeat(&mut self, repeats: bool, start: Option<f64>, end: Option<f64>) {
        if let Some(audition) = &mut self.audition {
            audition.set_repeat(repeating(repeats, start, end));
        }
    }

    /// How loud everything is heard, as an amplitude from 0 to 1.
    pub fn loud(&mut self, gain: f64) {
        self.gain = gain;
        if let Some(audition) = &mut self.audition {
            audition.set_volume(gain);
        }
    }

    /// Where it is: `{ position, length, paused }`, in seconds. `null` when
    /// nothing is heard.
    pub fn place(&mut self) -> JsonValue {
        let place = self.audition.as_mut().and_then(Audition::place);
        place.map_or(JsonValue::Null, |place| {
            json!({ "position": place.position, "length": place.length, "paused": place.paused })
        })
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
    fn start(&mut self, file: &str, repeat: Repeat) -> Result<u32, String> {
        self.turn += 1;
        let audition = match &mut self.audition {
            Some(audition) => audition,
            empty => {
                let audition = Audition::new().map_err(|error| error.to_string())?;
                audition.set_volume(self.gain);
                empty.insert(audition)
            }
        };
        let path = SoundFile::Path(self.root.join(file));
        audition
            .play(file, path, repeat)
            .map_err(|error| error.to_string())?;
        Ok(self.turn)
    }
}

fn repeating(repeats: bool, start: Option<f64>, end: Option<f64>) -> Repeat {
    match repeats {
        true => Repeat::Loop {
            start: start.unwrap_or(0.0),
            end,
        },
        false => Repeat::Once,
    }
}
