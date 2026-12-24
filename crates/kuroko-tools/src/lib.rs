//! What the `kuroko` command, its MCP server and Kuroko Studio share:
//! starting a game, reading it from its folder, changing single values of
//! its files, compiling its own screens, saying what is wrong with it, and
//! exporting it.
//!
//! These use the file system and other programs, unlike the core crates, and
//! leave it to their caller to show what they return.

pub mod archive;
pub mod assets;
mod beside;
pub mod cache;
pub mod change;
mod effects;
pub mod exchange;
pub mod export;
pub mod fault;
pub mod fetch;
pub mod files;
mod finding;
mod game;
mod icon;
pub mod import;
pub mod init;
pub mod json_edit;
pub mod keys;
pub mod layers;
pub mod live;
pub mod patch;
mod pictures;
pub mod player;
pub mod playtest;
pub mod psd;
pub mod release;
pub mod report;
pub mod ui;
pub mod voices;
pub mod yaml_edit;

pub use effects::check;
pub use finding::Finding;
pub use game::Game;

/// Hears what is being done, for work that takes a while.
pub type Progress<'a> = &'a dyn Fn(&str);
