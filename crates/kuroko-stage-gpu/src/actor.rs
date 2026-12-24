//! Characters that move by themselves, such as Live2D and Spine models.
//!
//! Kuroko brings none: their runtimes have licenses of their own. A program
//! that does hands a [`DynamicActorFactory`] to its
//! [`StageView`](crate::StageView). Where it takes a character, its renderer
//! draws them into a picture of their own, and the stage does with it what it
//! does with a sprite: it places, fades and lights it as one.

use std::time::Duration;

use kuroko_vm::CharacterSnapshot;
use nsh_gpu::wgpu;

/// Makes the renderers of the characters it knows how to draw.
pub trait DynamicActorFactory: Send + 'static {
    /// The renderer of `character`, or `None` to have them drawn from their
    /// pictures. What the character's card names is in `character.layers`,
    /// with the addresses [`StageView`](crate::StageView) was given.
    fn make(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        character: &CharacterSnapshot,
    ) -> Option<Box<dyn DynamicActorRenderer>>;
}

/// Draws one character for as long as they are on stage.
pub trait DynamicActorRenderer: Send {
    /// The model's width over its height. It stands as tall as a sprite.
    fn aspect(&self) -> f32;

    /// The character changed: another expression, or they speak. Returns
    /// whether this renderer still draws them; if not, the factory is asked
    /// for another one.
    fn show(&mut self, character: &CharacterSnapshot) -> bool;

    /// Whether the next picture is another one without any change, as while a
    /// model breathes.
    fn animating(&self) -> bool {
        true
    }

    /// Draws the character at one moment, over all of
    /// [`target`](ActorFrame::target). What it does not cover stays clear.
    fn render(&mut self, frame: &mut ActorFrame<'_>);
}

/// One picture of a character to draw.
#[non_exhaustive]
pub struct ActorFrame<'a> {
    /// The stage's device.
    pub device: &'a wgpu::Device,
    /// Its queue.
    pub queue: &'a wgpu::Queue,
    /// What the picture is drawn with; the stage submits it.
    pub encoder: &'a mut wgpu::CommandEncoder,
    /// Where it is drawn, as sRGB values with premultiplied alpha.
    pub target: &'a wgpu::TextureView,
    /// The target's format.
    pub format: wgpu::TextureFormat,
    /// The target's width in pixels.
    pub width: u32,
    /// The target's height in pixels.
    pub height: u32,
    /// The time that passed on stage. It stands still under a menu.
    pub time: Duration,
    /// How far the mouth is open, from 0 to 1.
    pub mouth: f32,
}
