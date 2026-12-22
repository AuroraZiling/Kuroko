//! What the `kuroko` command and Kuroko Studio share: starting a game,
//! reading it from its folder, compiling its own screens, and exporting it.
//!
//! These use the file system and other programs, unlike the core crates, and
//! leave it to their caller to show what they return.

pub mod export;
pub mod files;
mod finding;
mod game;
pub mod init;
pub mod player;
pub mod playtest;
pub mod ui;

pub use finding::Finding;
pub use game::Game;

/// Hears what is being done, for work that takes a while.
pub type Progress<'a> = &'a dyn Fn(&str);
