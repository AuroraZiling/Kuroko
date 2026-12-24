//! Live2D models for Kuroko.
//!
//! What computes them is Live2D's own core library. It is not open source and
//! not a part of Kuroko: whoever makes a game with Live2D models gets it from
//! Live2D, under Live2D's terms, and puts it beside the game's program. This
//! crate only knows the functions that Live2D documents, and finds them in the
//! library when the program runs.
//!
//! `core` calls the library, `moc` holds a model in it, `files` reads what lies
//! beside a model, `swing` moves hair and clothes, and `model` puts all of it
//! together.

mod core;
mod files;
mod moc;
mod model;
mod swing;

use std::{path::PathBuf, sync::Arc};

use kuroko_model::{Files, ModelError, Opened, Reader};
use thiserror::Error;

use crate::core::Core;

/// Where a computer says that the library is.
pub const PLACE: &str = "KUROKO_LIVE2D_CORE";

/// What the library is called.
pub const LIBRARY: &str = if cfg!(target_os = "windows") {
    "Live2DCubismCore.dll"
} else if cfg!(target_vendor = "apple") {
    "libLive2DCubismCore.dylib"
} else {
    "libLive2DCubismCore.so"
};

/// Why there are no Live2D models.
#[derive(Debug, Error)]
pub enum CoreError {
    /// It is not there.
    #[error(
        "there is no `{LIBRARY}`: get it from Live2D, and put it beside the program or say \
         where it is with {PLACE}"
    )]
    NoLibrary,
    /// It cannot be used.
    #[error("cannot use {file}: {reason}")]
    Broken {
        /// The library's file.
        file: String,
        /// What is wrong with it.
        reason: String,
    },
}

/// Opens Live2D models.
#[derive(Clone)]
pub struct Live2d {
    core: Arc<Core>,
}

impl Live2d {
    /// With the library that [`PLACE`] names, or else the one beside the
    /// program that runs.
    ///
    /// A game's folder is never looked into: opening somebody's game must not
    /// run what lies in it.
    pub fn find() -> Result<Self, CoreError> {
        let said = std::env::var_os(PLACE).map(PathBuf::from);
        let beside = || {
            let program = std::env::current_exe().ok()?;
            Some(program.parent()?.join(LIBRARY))
        };
        let file = said.or_else(|| beside().filter(|file| file.is_file()));
        let file = file.ok_or(CoreError::NoLibrary)?;
        let core = Core::load(&file).map_err(|reason| CoreError::Broken {
            file: file.display().to_string(),
            reason,
        })?;
        Ok(Self {
            core: Arc::new(core),
        })
    }

    /// The version of the library.
    pub fn version(&self) -> String {
        let version = self.core.version();
        let (major, minor, patch) = (version >> 24, version >> 16 & 0xff, version & 0xffff);
        format!("{major}.{minor}.{patch}")
    }
}

impl Reader for Live2d {
    fn name(&self) -> &'static str {
        "Live2D"
    }

    fn takes(&self, file: &str) -> bool {
        file.to_ascii_lowercase().ends_with(".model3.json")
    }

    fn open(&self, file: &str, files: &Files) -> Result<Opened, ModelError> {
        model::open(&self.core, file, files)
    }
}
