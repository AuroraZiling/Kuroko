//! The voice of Windows and macOS.

use tts::Tts;

use crate::{
    speaker::{Engine, SpeechError},
    voice::Voice,
};

impl From<tts::Error> for SpeechError {
    fn from(error: tts::Error) -> Self {
        Self::System(error.to_string())
    }
}

pub(crate) struct System {
    tts: Tts,
    voices: Vec<tts::Voice>,
    own: Option<String>,
}

impl System {
    pub(crate) fn open() -> Result<Self, SpeechError> {
        let tts = Tts::default()?;
        let voices = tts.voices()?;
        if voices.is_empty() {
            return Err(SpeechError::System("no voice is installed".to_owned()));
        }
        let own = tts.voice().ok().flatten().map(|voice| voice.id());
        Ok(Self { tts, voices, own })
    }
}

impl Engine for System {
    fn voices(&self) -> Vec<Voice> {
        let voice = |voice: &tts::Voice| Voice {
            id: voice.id(),
            name: voice.name(),
            language: voice.language().to_string(),
        };
        self.voices.iter().map(voice).collect()
    }

    fn own(&self) -> Option<String> {
        self.own.clone()
    }

    fn start(
        &mut self,
        text: &str,
        voice: Option<&Voice>,
        speed: f32,
        volume: f32,
    ) -> Result<(), SpeechError> {
        // A language nobody here knows is left to the system's own.
        let id = voice.map(|voice| &voice.id).or(self.own.as_ref());
        if let Some(voice) = self.voices.iter().find(|voice| Some(&voice.id()) == id) {
            self.tts.set_voice(voice)?;
        }
        let rate = if cfg!(target_os = "macos") {
            // Its scale is steeper: twice the usual rate is four times as fast.
            self.tts.normal_rate() * speed.sqrt()
        } else {
            self.tts.normal_rate() * speed
        };
        self.tts
            .set_rate(rate.clamp(self.tts.min_rate(), self.tts.max_rate()))?;
        self.tts.set_volume(volume * self.tts.max_volume())?;
        self.tts.speak(text, true)?;
        Ok(())
    }

    fn speaks(&mut self) -> bool {
        self.tts.is_speaking().unwrap_or(false)
    }

    fn stop(&mut self) {
        let _ = self.tts.stop();
    }
}
