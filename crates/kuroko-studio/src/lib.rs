//! Kuroko Studio's native module, `kuroko/studio`.
//!
//! [`StudioProject`] is an open game: its files on disk with the edits that
//! are not saved yet ([`workspace`]), and everything that is done with them.
//! [`StudioScript`] turns scenes into the visual editor's documents and back.
//! The interface is `packages/kuroko-studio-ui`.

pub mod card;
pub mod change;
pub mod complete;
mod dialog;
pub mod document;
pub mod editor;
pub mod import;
pub mod json_edit;
pub mod language;
mod pictures;
pub mod playtest;
mod project;
pub mod search;
pub mod snapshot;
pub mod stage;
pub mod text;
pub mod watch;
pub mod workspace;
pub mod yaml_edit;

use nsh_base::rich_editor::extensions::extension::RichExtensionRegistry;
use nsh_core::prelude::*;

pub use crate::dialog::StudioDialogs;
pub use crate::project::{StudioPlaytest, StudioProject, StudioScript};

/// What TSX imports from `kuroko/studio`.
#[native_module("kuroko/studio")]
fn native(registry: &mut Registry) {
    registry.setup(language::register);
    registry.rich_extension(editor::EXTENSION, editor::extension);
    registry.class::<StudioProject>();
    registry.class::<StudioPlaytest>();
    registry.module::<StudioScript>();
    registry.module::<StudioDialogs>();
}
