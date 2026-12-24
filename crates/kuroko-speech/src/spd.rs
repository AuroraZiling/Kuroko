//! The voice of a Linux desktop: Speech Dispatcher, through its own program.

use std::process::{Child, Command, Stdio};

use crate::{
    speaker::{Engine, SpeechError},
    voice::Voice,
};

const PROGRAM: &str = "spd-say";

pub(crate) struct Spd {
    voices: Vec<Voice>,
    saying: Option<Child>,
}

impl Spd {
    pub(crate) fn open() -> Result<Self, SpeechError> {
        let listed = Command::new(PROGRAM)
            .arg("--list-synthesis-voices")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| SpeechError::System(format!("`{PROGRAM}`: {error}")))?;
        Ok(Self {
            voices: voices(&String::from_utf8_lossy(&listed.stdout)),
            saying: None,
        })
    }
}

/// The voices of the table `spd-say` prints: a name, which may have spaces, a
/// language, and a variant. A synthesizer lists each of its voices again with
/// every variant it has, such as `whisper`: those are left out.
fn voices(table: &str) -> Vec<Voice> {
    let mut voices: Vec<Voice> = Vec::new();
    for line in table.lines().skip(1) {
        let words: Vec<_> = line.split_whitespace().collect();
        let [name @ .., language, variant] = &words[..] else {
            continue;
        };
        let name = name.join(" ");
        if name.is_empty() || !variant.eq_ignore_ascii_case("none") {
            continue;
        }
        if voices.iter().all(|voice| voice.id != name) {
            voices.push(Voice {
                id: name.clone(),
                name,
                language: (*language).to_owned(),
            });
        }
    }
    voices
}

/// A speed as `spd-say` takes it: from -100 to 100, and 0 is the usual.
fn rate(speed: f32) -> i32 {
    // Three times the usual is the fastest.
    (speed.ln() / 3.0_f32.ln() * 100.0)
        .round()
        .clamp(-100.0, 100.0) as i32
}

impl Engine for Spd {
    fn voices(&self) -> Vec<Voice> {
        self.voices.clone()
    }

    fn own(&self) -> Option<String> {
        None
    }

    fn start(
        &mut self,
        text: &str,
        voice: Option<&Voice>,
        speed: f32,
        volume: f32,
    ) -> Result<(), SpeechError> {
        let mut say = Command::new(PROGRAM);
        say.arg("--wait").arg("--rate").arg(rate(speed).to_string());
        // Its quietest is -100, and its loudest 100.
        say.arg("--volume")
            .arg((volume * 200.0 - 100.0).round().to_string());
        if let Some(voice) = voice {
            say.arg("--language").arg(&voice.language);
            say.arg("--synthesis-voice").arg(&voice.id);
        }
        let saying = say
            .args(["--", text])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| SpeechError::System(format!("`{PROGRAM}`: {error}")))?;
        self.saying = Some(saying);
        Ok(())
    }

    fn speaks(&mut self) -> bool {
        let speaks = matches!(self.saying.as_mut().map(Child::try_wait), Some(Ok(None)));
        if !speaks {
            self.saying = None;
        }
        speaks
    }

    fn stop(&mut self) {
        let Some(mut saying) = self.saying.take() else {
            return;
        };
        // What was handed over is said even when the program is gone.
        let _ = Command::new(PROGRAM)
            .arg("--stop")
            .stdin(Stdio::null())
            .status();
        let _ = saying.kill();
        let _ = saying.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_of_voices_is_read() {
        let table = "                     NAME    LANGUAGE     VARIANT
        English (America)       en-US        none
                 Japanese          ja        none
        English (America)       en-US     whisper
";
        let voices = voices(table);
        let found: Vec<_> = voices
            .iter()
            .map(|voice| (voice.id.as_str(), voice.language.as_str()))
            .collect();
        assert_eq!(found, [("English (America)", "en-US"), ("Japanese", "ja")]);
    }

    #[test]
    fn a_speed_is_a_rate() {
        assert_eq!([0.5, 1.0, 3.0].map(rate), [-63, 0, 100]);
    }
}
