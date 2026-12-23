//! Draws Kuroko's stage on the graphics card.
//!
//! [`StageView`] is the stage as a GPU view of NSH: the player's interface
//! hands it the same states it would draw with views, and everything that
//! moves is moved here, away from the interface's thread. [`Offscreen`] takes
//! pictures of a stage without a window.
//!
//! The parts, from the story to the screen: `scene` knows where everything is
//! at a moment, `shelf` has the pictures and `card` draws those that are
//! missing, `painter` says what is drawn in which order, and `gpu` draws it.
//!
//! A stage drawn here looks like one drawn by
//! `packages/kuroko-player-ui/src/stage`, which takes over where there is no
//! graphics card and on the web. Only here are transitions that follow a mask,
//! pieces of weather that hang in space, and characters who fade as one.

mod actor;
mod card;
mod gpu;
mod offscreen;
mod painter;
mod scene;
mod shelf;
mod tween;
mod view;

pub use nsh_gpu::wgpu;

pub use crate::{
    actor::{ActorFrame, DynamicActorFactory, DynamicActorRenderer},
    offscreen::{Offscreen, OffscreenError},
    scene::StageState,
    view::StageView,
};

/// What the player's interface calls the stage's renderer.
pub const STAGE_VIEW: &str = "kuroko.stage";
