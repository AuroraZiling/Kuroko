//! The voice of the system for the player: reads text aloud.
//!
//! A [`Speaker`] has one thread, which owns the voice and says one text at a
//! time. A browser speaks for the page, and a phone has its own reader, so
//! there is a voice here on desktops only.

#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod spd;
mod speaker;
#[cfg(any(windows, target_os = "macos"))]
mod system;
mod voice;

pub use crate::{
    speaker::{Said, Speaker, SpeechError},
    voice::{Manner, Voice},
};
