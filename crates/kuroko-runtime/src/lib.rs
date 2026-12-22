//! The native module of Kuroko's player, `kuroko/runtime`.
//!
//! [`Player`] is one player at one game: the [VM](kuroko_vm), its sound and
//! what is kept on the device. [`KurokoSession`] is the same as a class for
//! TSX, with storage, and [`KurokoLink`] is the line to a Studio. The
//! TypeScript types of their JSON are in
//! `packages/kuroko-player-ui/src/runtime/protocol.ts`.
//!
//! On the web the sound commands of each step go to
//! `packages/kuroko-web-audio`; elsewhere they are played here.

mod game;
mod language;
mod link;
mod player;
mod remote;
mod save;
mod session;
mod sound;

use nsh_core::prelude::*;

pub use crate::{
    game::{
        BUNDLE_FILE, CastInfo, GAME_VARIABLE, Game, GameError, GameInfo, LanguageInfo, StageInfo,
    },
    link::{KurokoLink, STUDIO_VARIABLE},
    player::{Click, EndingEntry, Frame, Gallery, GalleryEntry, Player, RemoteError, Step},
    remote::{COMMAND_EVENT, REPORT_EVENT, RemoteCommand, RemoteEvent},
    save::{SaveInfo, StoredSave},
    session::KurokoSession,
};

/// What TSX imports from `kuroko/runtime`.
#[native_module("kuroko/runtime")]
fn native(registry: &mut Registry) {
    registry.class::<KurokoSession>();
    registry.class::<KurokoLink>();
}
