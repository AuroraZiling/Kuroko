//! The native module of Kuroko's player, `kuroko/runtime`.
//!
//! [`Player`] is one player at one game: the [VM](kuroko_vm), its sound and
//! what is kept on the device. [`KurokoSession`] is the same as a class for
//! TSX, with storage, and [`KurokoLink`] is the line to a Studio. The
//! TypeScript types of their JSON are in
//! `packages/kuroko-player-ui/src/runtime/protocol.ts`.
//!
//! On the web the sound commands of each step go to
//! `packages/kuroko-web-audio`; elsewhere they are played here. Elsewhere the
//! module also has the stage that is drawn on the graphics card,
//! [`kuroko_stage_gpu`].

mod game;
mod language;
mod link;
#[cfg(not(target_arch = "wasm32"))]
mod packs;
mod pads;
mod player;
mod remote;
mod save;
mod session;
mod sound;
mod speech;

use nsh_core::prelude::*;

pub use crate::{
    game::{
        BUNDLE_FILE, CastInfo, GAME_VARIABLE, Game, GameError, GameInfo, LanguageInfo, PackProblem,
        PackProblemKind, PackState, StageInfo,
    },
    link::{KurokoLink, STUDIO_VARIABLE},
    pads::KurokoPads,
    player::{
        Click, EndingEntry, Frame, Gallery, GalleryEntry, GalleryGroup, Glossary, InterfaceSound,
        MusicEntry, Player, RemoteError, Step,
    },
    remote::{COMMAND_EVENT, REPORT_EVENT, RemoteCommand, RemoteEvent},
    save::{Import, Mark, SaveError, SaveInfo, StoredSave},
    session::KurokoSession,
    speech::KurokoSpeech,
};

/// What TSX imports from `kuroko/runtime`.
#[native_module("kuroko/runtime")]
fn native(registry: &mut Registry) {
    registry.class::<KurokoSession>();
    registry.class::<KurokoLink>();
    registry.class::<KurokoPads>();
    registry.class::<KurokoSpeech>();
    #[cfg(not(target_arch = "wasm32"))]
    {
        use kuroko_stage_gpu::{STAGE_VIEW, StageView};
        use nsh_gpu::GpuRegistry as _;

        registry.gpu_renderer(STAGE_VIEW, StageView::new);
    }
}
