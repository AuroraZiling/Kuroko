//! Kuroko's 4-bus audio, with a fifth bus for the interface's own sounds.
//!
//! The VM describes sound as a stream of [`AudioCommand`]s. The [`Mixer`] is
//! the bus state machine that turns the stream into [`Op`]s on single sounds
//! and buses: which music fades out, which voice line is cut off, when music
//! and ambience duck. [`Audio`] runs those on an [`Output`]: `NativeOutput`,
//! which plays through [kira](https://docs.rs/kira), or [`SilentOutput`].
//!
//! On the web, `packages/kuroko-web-audio` runs the same commands with the Web
//! Audio API. Its state machine is tested against this one, over the cases of
//! `packages/kuroko-web-audio/conformance.json`.
//!
//! No sound is not an error: a missing file or device plays as silence, and a
//! voice line that cannot be heard ends at once, so auto-play never waits for
//! it.

#[cfg(not(target_arch = "wasm32"))]
mod ahead;
#[cfg(not(target_arch = "wasm32"))]
mod audition;
#[cfg(not(target_arch = "wasm32"))]
mod chain;
mod config;
mod engine;
#[cfg(not(target_arch = "wasm32"))]
mod line;
mod mixer;
#[cfg(not(target_arch = "wasm32"))]
mod native;

pub use kuroko_vm::{AudioCommand, Tone};

#[cfg(not(target_arch = "wasm32"))]
pub use crate::{
    audition::{Audition, Place},
    native::{NativeOutput, SoundFile, SoundSource, folder, length},
};
pub use crate::{
    config::AudioBusConfig,
    engine::{Audio, Output, OutputError, SilentOutput},
    mixer::{AudioEvent, Bus, Mixer, Op, Repeat, SoundId},
};
