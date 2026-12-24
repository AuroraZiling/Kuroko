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
//!
//! A stage drawn here looks like one drawn by
//! `packages/kuroko-player-ui/src/stage`, which takes over where there is no
//! graphics card and on the web. That package's `tests/stage.test.tsx` compares
//! the pictures of both.
//!
//! A video is not drawn here: the interface has it under the view, which is
//! clear wherever the video is to be seen.

mod actor;
mod alarm;
mod card;
mod gpu;
mod offscreen;
mod painter;
mod play;
mod scene;
mod shelf;
mod strength;
mod tween;
mod view;

pub use nsh_gpu::wgpu;

pub use crate::{
    actor::{ActorFrame, DynamicActorFactory, DynamicActorRenderer},
    offscreen::{Offscreen, OffscreenError},
    painter::StageExtras,
    scene::StageState,
    view::StageView,
};

/// What the player's interface calls the stage's renderer.
pub const STAGE_VIEW: &str = "kuroko.stage";
