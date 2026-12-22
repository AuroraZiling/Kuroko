use std::{cell::RefCell, rc::Rc};

use kuroko_audio::{
    Audio, AudioBusConfig, AudioCommand, AudioEvent, Op, Output, OutputError, SilentOutput, SoundId,
};

use crate::{bgm, voice};

/// Keeps what it is told; files named `missing` fail.
#[derive(Clone, Default)]
struct Recorder(Rc<RefCell<(Vec<Op>, Vec<SoundId>)>>);

impl Output for Recorder {
    fn run(&mut self, op: &Op) -> Result<(), OutputError> {
        self.0.borrow_mut().0.push(op.clone());
        match op {
            Op::Start { path, .. } if path == "missing" => Err(OutputError::Read {
                path: path.clone(),
                source: std::io::ErrorKind::NotFound.into(),
            }),
            _ => Ok(()),
        }
    }

    fn finished(&mut self) -> Vec<SoundId> {
        std::mem::take(&mut self.0.borrow_mut().1)
    }
}

fn ended(key: &str) -> AudioEvent {
    AudioEvent::VoiceEnded {
        key: key.to_owned(),
    }
}

#[test]
fn a_voice_reports_its_end() {
    let recorder = Recorder::default();
    let mut audio = Audio::new(recorder.clone(), AudioBusConfig::default());
    audio.run(&[bgm("a", 0), voice("v1")]);
    assert_eq!(audio.poll(), []);
    assert!(audio.voice_playing());
    recorder.0.borrow_mut().1.push(SoundId(2));
    assert_eq!(audio.poll(), [ended("v1")]);
    assert!(!audio.voice_playing());
}

#[test]
fn a_missing_voice_ends_at_once_and_music_comes_back() {
    let recorder = Recorder::default();
    let mut audio = Audio::new(recorder.clone(), AudioBusConfig::default());
    audio.run(&[bgm("a", 0), voice("missing")]);
    assert_eq!(audio.poll(), [ended("missing")]);
    let ops = &recorder.0.borrow().0;
    assert!(matches!(ops.last(), Some(Op::Bus { gain: 1.0, .. })));
}

#[test]
fn without_a_device_nothing_waits() {
    let mut audio = Audio::new(SilentOutput, AudioBusConfig::default());
    audio.run(&[
        bgm("a", 500),
        voice("v1"),
        AudioCommand::Advance,
        voice("v2"),
    ]);
    assert_eq!(audio.poll(), [ended("v1"), ended("v2")]);
    audio.run(&[AudioCommand::StopAll { fade_ms: 100 }]);
    assert_eq!(audio.poll(), []);
}
