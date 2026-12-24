//! What there is to draw of a model.

use std::ops::Range;

use bytemuck::{Pod, Zeroable};
use serde::Serialize;

/// A corner of a mesh.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default, Pod, Zeroable)]
pub struct Vertex {
    /// Where it lies, to the right and down.
    pub at: [f32; 2],
    /// Where it lies in the picture, from 0 to 1.
    pub uv: [f32; 2],
}

/// Where a model lies in its own measure, with `y` down.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize)]
pub struct Bounds {
    /// The left edge.
    pub left: f32,
    /// The upper edge.
    pub top: f32,
    /// How wide it is.
    pub width: f32,
    /// How high it is.
    pub height: f32,
}

impl Bounds {
    /// What holds all the corners; nothing where there are none.
    pub fn around(corners: impl IntoIterator<Item = [f32; 2]>) -> Option<Self> {
        let mut least = [f32::INFINITY; 2];
        let mut most = [f32::NEG_INFINITY; 2];
        for corner in corners {
            for side in 0..2 {
                least[side] = least[side].min(corner[side]);
                most[side] = most[side].max(corner[side]);
            }
        }
        let bounds = Self {
            left: least[0],
            top: least[1],
            width: most[0] - least[0],
            height: most[1] - least[1],
        };
        let sound = bounds.width.is_finite() && bounds.height.is_finite();
        (sound && bounds.width > 0.0 && bounds.height > 0.0).then_some(bounds)
    }
}

/// What there is to draw of a model at a moment.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Drawing {
    /// The corners of all meshes.
    pub vertices: Vec<Vertex>,
    /// Which three corners each triangle has.
    pub indices: Vec<u32>,
    /// What only shows a part of others.
    pub masks: Vec<Mask>,
    /// What is drawn in a picture of its own first: each after those that it
    /// has in it, and the whole model last.
    pub groups: Vec<Group>,
}

/// What is drawn over each other, the farthest first.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    /// One after the other.
    pub steps: Vec<Step>,
}

/// One thing that is drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// A part of a picture, bent.
    Mesh(Mesh),
    /// What a group was drawn as.
    Group {
        /// Which one; it comes before the one this is in.
        group: usize,
        /// How it is drawn.
        paint: Paint,
    },
}

/// A part of a picture, bent.
#[derive(Debug, Clone, PartialEq)]
pub struct Mesh {
    /// Its place in the indices of the drawing.
    pub indices: Range<u32>,
    /// Which of the model's pictures it is cut out of.
    pub texture: usize,
    /// How it is drawn.
    pub paint: Paint,
}

/// How something is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Paint {
    /// How it changes what is behind it.
    pub mixing: Mixing,
    /// From 0 to 1.
    pub opacity: f32,
    /// What its colors are multiplied by.
    pub tint: [f32; 3],
    /// A light that is added to its colors, no brighter than white.
    pub screen: [f32; 3],
    /// The mask of the drawing that shows only a part of it.
    pub mask: Option<usize>,
}

impl Default for Paint {
    fn default() -> Self {
        Self {
            mixing: Mixing::Normal,
            opacity: 1.0,
            tint: [1.0; 3],
            screen: [0.0; 3],
            mask: None,
        }
    }
}

/// How something changes what is behind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Mixing {
    /// It lies over it.
    #[default]
    Normal,
    /// It darkens it.
    Multiply,
    /// It brightens it, no brighter than white.
    Screen,
    /// Of both, the brighter color stays.
    Lighten,
    /// It makes it glow.
    Dodge,
    /// Its light is added, no brighter than white.
    LinearDodge,
    /// Its light is added.
    Add,
    /// Its light is taken away.
    Subtract,
    /// What is bright in it turns the color around.
    Exclusion,
    /// It turns the color around.
    Inverse,
    /// What is behind it stays where this is.
    Keep,
    /// It is drawn only where something is.
    Clip,
    /// It cuts a hole.
    Cut,
}

impl Mixing {
    /// All of them.
    pub const ALL: [Self; 13] = [
        Self::Normal,
        Self::Multiply,
        Self::Screen,
        Self::Lighten,
        Self::Dodge,
        Self::LinearDodge,
        Self::Add,
        Self::Subtract,
        Self::Exclusion,
        Self::Inverse,
        Self::Keep,
        Self::Clip,
        Self::Cut,
    ];
}

/// What shows only a part of others.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mask {
    /// Whether everything is shown where none of the shapes is.
    pub open: bool,
    /// One after the other.
    pub shapes: Vec<Shape>,
}

/// What a mask is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    /// Its place in the indices of the drawing.
    pub indices: Range<u32>,
    /// The picture it is cut out of; without one, the whole mesh counts.
    pub texture: Option<usize>,
    /// Where the picture is fainter than this, it is not there at all. As
    /// faint as the picture is without it.
    pub threshold: Option<f32>,
    /// Whether it shows what it lies on, rather than hiding it.
    pub shows: bool,
}
