//! The deterministic, snapshotable visual novel VM.
//!
//! One reducer runs everything: playing, rollback, saves, Studio's
//! cursor-as-preview and headless playtests. The VM knows nothing of time,
//! windows or sound devices. A command such as [`Vm::step_advance`] returns a
//! [`Transition`]: the stage frames and audio commands on the way, and what
//! the player sees next. The host plays it and reports back.
//!
//! State has three tiers. [`StoryVars`] and [`StageState`] roll back and are
//! saved; the [`PersistentStore`] is separate and never rolls back.
//!
//! ```
//! use kuroko_project::{MemorySource, Project};
//! use kuroko_vm::{Beat, PersistentStore, Story, Vm};
//!
//! let source = MemorySource::new()
//!     .with("kuroko.json", r#"{ "schema_version": 1, "id": "com.example.a", "title": "A",
//!         "version": "1", "entry_scene": "main" }"#)
//!     .with("scenes/main.scene.md", "Hello.\n\n@ending done \"Done\"\n");
//! let story = Story::new(Project::load(&source).unwrap().project);
//! let mut vm = Vm::new(story.into(), PersistentStore::default());
//! assert!(matches!(vm.start().unwrap().view.beat, Beat::Line(_)));
//! assert!(matches!(vm.step_advance().unwrap().view.beat, Beat::Ended(_)));
//! ```

mod audio;
mod compile;
mod dice;
mod error;
mod explore;
mod glossary;
mod influence;
mod jump;
mod language;
mod map;
mod persistent;
mod playtest;
mod preload;
mod records;
mod reduce;
mod replay;
mod save;
mod snapshot;
mod stage;
mod story;
mod text;
mod vars;
mod view;
mod visits;
mod vm;

pub use kuroko_script::ast::Tone;

pub use crate::{
    audio::AudioCommand,
    dice::Dice,
    error::{Location, VmError},
    glossary::EntryView,
    jump::JumpOutcome,
    language::Origin,
    map::{MapEnding, MapPart, MapPicture, MapWay, StoryMap},
    persistent::{PersistentStore, Preferences, SelfVoicing, VoicePreference},
    playtest::{
        EndingReport, LabelRef, PlaytestLimits, PlaytestRunner, ReplayReport, RouteReport,
        RouteStep, SweepReport,
    },
    replay::ReplayView,
    save::{LoadOutcome, SAVE_FORMAT, SaveInfo, SaveSlot, SavedBeat, SavedCall},
    snapshot::{
        AnimationSnapshot, Backdrop, CharacterSnapshot, EffectSnapshot, StageCue, StageFrame,
        StageSnapshot, VideoSnapshot,
    },
    stage::{
        Bgm, Bgs, Blend, Camera, CharacterState, ImageState, LookState, NextBgm, PropState, SeLoop,
        StageState, VideoState,
    },
    story::{EndingInfo, GalleryImage, MusicPiece, Story},
    text::{TextMark, TextMarkKind, TextRun},
    vars::StoryVars,
    view::{
        BacklogEntry, Beat, CallView, ChoiceView, Decision, EndedView, FaceView, HudValue,
        LimitView, LineView, OptionView, PageLine, Speaker, Transition, VideoView, View, VoiceView,
        WaitView,
    },
    visits::Visits,
    vm::{BACKLOG_LIMIT, Interrupt, Vm},
};
