//! Characters that are models rather than pictures.
//!
//! A [`Reader`] opens the files of one kind of model, and the [`Model`] it
//! makes says what there is to draw at a moment: how its mesh lies, and with
//! which of its pictures, one over the other. It has no idea of a window or a
//! graphics card, and compiles for `wasm32-unknown-unknown`.
//!
//! Models of Inochi2D are read here ([`Inochi`]). Those of other kinds need a
//! reader of their own, which [`Readers::with`] adds.

mod drawing;
mod inochi;
#[cfg(feature = "sample")]
pub mod sample;
mod tga;

use std::{collections::BTreeMap, fmt, sync::Arc};

use serde::Serialize;
use thiserror::Error;

pub use crate::{
    drawing::{Bounds, Drawing, Group, Mask, Mesh, Mixing, Paint, Shape, Step, Vertex},
    inochi::Inochi,
};

/// The files of a model that were read so far, by their paths.
pub type Files = BTreeMap<String, Arc<[u8]>>;

/// Why there is no model.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ModelError {
    /// No reader takes such a file.
    #[error("this program has no reader for `{0}`")]
    NoReader(String),
    /// The file is of a version that the reader does not know.
    #[error("{0}")]
    Version(String),
    /// The file is not what it should be.
    #[error("{0}")]
    Broken(String),
    /// A file could not be read.
    #[error("cannot read `{file}`: {reason}")]
    Missing {
        /// Its path.
        file: String,
        /// What went wrong.
        reason: String,
    },
    /// What plays such models is not there, or refuses this one.
    #[error("{0}")]
    Runtime(String),
}

/// What a reader makes of the files it has.
pub enum Opened {
    /// It has to see these as well, by their paths.
    Needs(Vec<String>),
    /// The model.
    Model(Box<dyn Model>),
}

/// Opens the models of one kind.
pub trait Reader: Send + Sync {
    /// The name of the kind, as people know it.
    fn name(&self) -> &'static str;

    /// Whether the file is one of its models, going by the name.
    fn takes(&self, file: &str) -> bool;

    /// Opens the model `file`, which `files` has together with those that this
    /// asked for before.
    fn open(&self, file: &str, files: &Files) -> Result<Opened, ModelError>;
}

/// The readers a program has.
#[derive(Clone)]
pub struct Readers(Vec<Arc<dyn Reader>>);

impl Default for Readers {
    /// Those that need nothing else: the one of [`Inochi`].
    fn default() -> Self {
        Self(vec![Arc::new(Inochi)])
    }
}

impl fmt::Debug for Readers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = self.0.iter().map(|reader| reader.name());
        f.debug_list().entries(names).finish()
    }
}

impl Readers {
    /// Adds one.
    pub fn with(mut self, reader: Arc<dyn Reader>) -> Self {
        self.0.push(reader);
        self
    }

    /// Their names.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.0.iter().map(|reader| reader.name())
    }

    /// Whether one of them takes the file.
    pub fn takes(&self, file: &str) -> bool {
        self.0.iter().any(|reader| reader.takes(file))
    }

    /// Opens the model `file` with what was read of it so far.
    pub fn open(&self, file: &str, files: &Files) -> Result<Opened, ModelError> {
        let reader = self.0.iter().find(|reader| reader.takes(file));
        let reader = reader.ok_or_else(|| ModelError::NoReader(file.to_owned()))?;
        reader.open(file, files)
    }

    /// Opens the model `file`; `read` gives the content of a file, or says why
    /// there is none.
    pub fn read(
        &self,
        file: &str,
        mut read: impl FnMut(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Box<dyn Model>, ModelError> {
        let mut files = Files::new();
        let mut asked = vec![file.to_owned()];
        loop {
            for file in asked {
                let content = read(&file).map_err(|reason| ModelError::Missing {
                    file: file.clone(),
                    reason,
                })?;
                files.insert(file, content.into());
            }
            match self.open(file, &files)? {
                Opened::Model(model) => return Ok(model),
                Opened::Needs(more) => asked = more,
            }
            asked.retain(|file| !files.contains_key(file));
            if asked.is_empty() {
                let message = format!("`{file}` asks for the same files again");
                return Err(ModelError::Broken(message));
            }
        }
    }
}

/// The path of a file that a model names beside itself.
pub fn beside(file: &str, name: &str) -> Result<String, ModelError> {
    let folder = file.rsplit_once('/').map(|(folder, _)| folder);
    let wrong = |part: &str| part.is_empty() || part == ".." || part.contains([':', '\\', '#']);
    let parts: Vec<_> = name.split('/').filter(|part| *part != ".").collect();
    if parts.is_empty() || parts.iter().any(|part| wrong(part)) {
        let message = format!("`{file}` names `{name}`, which is no file in its folder");
        return Err(ModelError::Broken(message));
    }
    let name = parts.join("/");
    Ok(folder.map_or(name.clone(), |folder| format!("{folder}/{name}")))
}

/// A model that was opened.
pub trait Model: Send {
    /// What it has.
    fn about(&self) -> &About;

    /// Another one like it that does nothing yet and has no pictures of its
    /// own.
    fn again(&self) -> Box<dyn Model>;

    /// Hands over its pictures. Meshes name them by their places.
    fn take_textures(&mut self) -> Vec<Texture>;

    /// Takes the look it has at a moment.
    fn act(&mut self, acting: &Acting<'_>);

    /// What there is to draw of the look it has.
    fn drawing(&self) -> &Drawing;
}

/// A picture that meshes are cut out of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Texture {
    /// A PNG, JPEG or WebP file.
    File {
        /// Its content.
        bytes: Vec<u8>,
        /// Whether its colors are already as faint as its alpha says.
        premultiplied: bool,
    },
    /// Four bytes a pixel, the colors as they are, not as faint as the alpha
    /// says.
    Pixels {
        /// How many there are in a row.
        width: u32,
        /// How many rows there are.
        height: u32,
        /// From the left top.
        rgba: Vec<u8>,
    },
}

/// What a model has.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct About {
    /// Where it lies when it does nothing.
    pub bounds: Bounds,
    /// What it can be told to do.
    pub motions: Vec<MotionInfo>,
    /// The faces it comes with.
    pub expressions: Vec<String>,
    /// What moves in it.
    pub parameters: Vec<Parameter>,
    /// The clothes it comes with, or whatever else can be changed as a whole.
    pub skins: Vec<String>,
    /// The parameters that open its mouth, where it says so.
    pub mouth: Vec<String>,
    /// The parameters that close its eyes, where it says so.
    pub blink: Vec<String>,
}

/// Something a model can be told to do.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MotionInfo {
    /// Its name.
    pub name: String,
    /// How many seconds it takes.
    pub seconds: f32,
}

/// Something that moves in a model.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Parameter {
    /// Its name.
    pub name: String,
    /// The least it can be.
    pub least: f32,
    /// What it is when nobody says.
    pub usual: f32,
    /// The most it can be.
    pub most: f32,
}

impl Parameter {
    /// The end that is farther from what it usually is: what opens a mouth, or
    /// closes an eye.
    pub fn far_end(&self) -> f32 {
        match self.usual - self.least > self.most - self.usual {
            true => self.least,
            false => self.most,
        }
    }
}

impl About {
    /// The parameter with this name.
    pub fn parameter(&self, name: &str) -> Option<&Parameter> {
        self.parameters
            .iter()
            .find(|parameter| parameter.name == name)
    }

    /// How long the motion takes, if there is one with this name.
    pub fn motion(&self, name: &str) -> Option<f32> {
        let motion = self.motions.iter().find(|motion| motion.name == name);
        motion.map(|motion| motion.seconds)
    }

    /// Finds what opens the mouth and closes the eyes by the names that people
    /// give to such parameters, where the model does not say.
    pub fn guess(&mut self) {
        let names = |fits: &dyn Fn(&str) -> bool| -> Vec<String> {
            let parameters = self.parameters.iter();
            let fitting = parameters.filter(|one| fits(&one.name.to_lowercase()));
            fitting.map(|one| one.name.clone()).collect()
        };
        if self.mouth.is_empty() {
            let mut mouth = names(&|name| name.contains("mouth") && name.contains("open"));
            if mouth.is_empty() {
                mouth = names(&|name| name.contains("mouth"));
            }
            // One is enough: others are how wide it is, or a smile.
            let better = mouth.iter().find(|name| name.ends_with(['y', 'Y']));
            let one = better.or(mouth.first()).cloned();
            self.mouth = one.into_iter().collect();
        }
        if self.blink.is_empty() {
            self.blink = names(&|name| name.contains("blink"));
        }
        if self.blink.is_empty() {
            let lids = ["open", "close"];
            self.blink = names(&|name| {
                name.contains("eye")
                    && !name.contains("brow")
                    && lids.iter().any(|lid| name.contains(lid))
            });
        }
    }
}

/// The look a model has at a moment, or what it is told for it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Acting<'a> {
    /// What it does, one over the other.
    pub motions: &'a [Playing],
    /// What it is told to hold, over that.
    pub settings: &'a [Setting],
    /// What it wears.
    pub skin: Option<&'a str>,
    /// How many seconds passed since the last look. Hair and clothes swing for
    /// so long; without it, they hang still.
    pub passed: Option<f32>,
}

/// Something a model does.
#[derive(Debug, Clone, PartialEq)]
pub struct Playing {
    /// The name of the motion, or of one of its expressions.
    pub name: String,
    /// How long it has been at it.
    pub seconds: f32,
    /// Whether it begins again at the end, rather than staying there.
    pub looped: bool,
    /// How much of it is to be seen, up to 1.
    pub weight: f32,
}

/// What a parameter is told to be.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting {
    /// Its name.
    pub parameter: String,
    /// What it is to be.
    pub value: f32,
    /// How much of it is to be seen, up to 1.
    pub weight: f32,
}
