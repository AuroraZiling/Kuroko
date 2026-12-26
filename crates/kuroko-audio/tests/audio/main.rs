//! Tests of the audio layer: the state machine alone, and the native output
//! rendering to memory instead of a sound device.
#![allow(missing_docs)]

mod audition;
mod engine;
mod mixer;
mod native;

use kuroko_audio::AudioCommand;

pub(crate) fn bgm(path: &str, fade_ms: u32) -> AudioCommand {
    AudioCommand::PlayBgm {
        key: path.to_owned(),
        path: Some(path.to_owned()),
        fade_ms,
        volume: 1.0,
        loop_start: None,
        loop_end: None,
        tone: kuroko_audio::Tone::default(),
        next: None,
    }
}

pub(crate) fn voice(path: &str) -> AudioCommand {
    AudioCommand::PlayVoice {
        key: path.to_owned(),
        path: Some(path.to_owned()),
        character: None,
        gain: 1.0,
    }
}
