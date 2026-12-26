//! Kuroko Studio's native module, `kuroko/studio`.
//!
//! [`StudioProject`] is an open game: its files on disk with the edits that
//! are not saved yet ([`workspace`]), and everything that is done with them.
//! [`StudioScript`] turns scenes into the visual editor's documents and back.
//! The interface is `packages/kuroko-studio-ui`.

pub mod agent;
mod calls;
pub mod capture;
pub mod card;
pub mod complete;
pub mod condition;
pub mod cover;
mod dialog;
pub mod document;
pub mod editor;
mod example;
mod find;
pub mod flow;
pub mod language;
mod listen;
mod manuscript;
mod pictures;
pub mod playtest;
mod project;
mod records;
mod sample;
pub mod search;
pub mod snapshot;
pub mod stage;
mod step;
pub mod text;
mod uses;
mod variables;
pub mod watch;
pub mod workspace;

use nsh_base::rich_editor::extensions::extension::RichExtensionRegistry;
use nsh_core::prelude::*;

pub use crate::dialog::StudioDialogs;
pub use crate::example::StudioExample;
pub use crate::listen::StudioListener;
pub use crate::project::{StudioPlaytest, StudioProject, StudioScript};

/// What TSX imports from `kuroko/studio`.
#[native_module("kuroko/studio")]
fn native(registry: &mut Registry) {
    registry.setup(language::register);
    registry.rich_extension(editor::EXTENSION, editor::extension);
    registry.class::<StudioProject>();
    registry.class::<StudioPlaytest>();
    registry.class::<StudioListener>();
    registry.class::<StudioExample>();
    registry.module::<StudioScript>();
    registry.module::<StudioDialogs>();
}
