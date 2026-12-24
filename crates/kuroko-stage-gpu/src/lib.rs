//! Draws Kuroko's stage on the graphics card.
//!
//! [`StageView`] is the stage as a GPU view of NSH: the player's interface
//! hands it the same states it would draw with views, and everything that
//! moves is moved here, away from the interface's thread. [`Offscreen`] takes
//! pictures of a stage without a window.
//!
//! The parts, from the story to the screen: `scene` knows where everything is
//! at a moment, `play` what everyone does by themselves and `strength` which
//! effects are on, `shelf` has the pictures and `card` draws those that are
//! missing, `painter` says what is drawn in which order, and `gpu` draws it.
//! For characters that are models, `performer` says what the model does, and
//! `figure` draws it into a picture that is on stage as any other.
//!
//! A stage drawn here looks like one drawn by
//! `packages/kuroko-player-ui/src/stage`, which takes over where there is no
//! graphics card and in browsers without WebGPU. That package's
//! `tests/stage.test.tsx` compares the pictures of both.
//!
//! In a browser there are no threads, no files and no fonts to read. The
//! `_web` modules have the browser do it: `read` fetches pictures, `letters`
//! writes on cards and `alarm` waits.
//!
//! A video is not drawn here: the interface has it under the view, which is
//! clear wherever the video is to be seen.

#[cfg_attr(target_arch = "wasm32", path = "alarm_web.rs")]
mod alarm;
mod card;
mod figure;
mod gpu;
#[cfg_attr(target_arch = "wasm32", path = "letters_web.rs")]
mod letters;
mod models;
#[cfg(not(target_arch = "wasm32"))]
mod offscreen;
mod painter;
mod performer;
mod play;
#[cfg_attr(target_arch = "wasm32", path = "read_web.rs")]
mod read;
mod scene;
mod shelf;
mod strength;
mod tween;
mod view;

pub use nsh_gpu::wgpu;

#[cfg(not(target_arch = "wasm32"))]
pub use crate::offscreen::{Offscreen, OffscreenError};
pub use crate::{models::readers, painter::StageExtras, scene::StageState, view::StageView};

/// What the player's interface calls the stage's renderer.
pub const STAGE_VIEW: &str = "kuroko.stage";
