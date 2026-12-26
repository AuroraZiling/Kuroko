//! The Kuroko project model.
//!
//! A project is a plain directory: `kuroko.json`, `theme.json`,
//! `characters/*.yaml`, `scenes/*.scene.md`, `animations/*.yaml`, `world/*.md`,
//! `glossary/*.md`, `directives.yaml`, `ui/extensions.json`, `data/*/*.yaml`,
//! `locales/*.json` and `assets/`. This crate loads one from any
//! [`ProjectSource`] (a directory, memory, or an exported [`ProjectBundle`]),
//! validates it into stable `KRK-*` diagnostics, and answers the questions
//! every tool shares: which character a name means, which file an asset key
//! names, how labels connect, and where a saved position is in an edited
//! script.
//!
//! It has no UI dependency and compiles for `wasm32-unknown-unknown`.

mod assets;
mod beats;
mod bundle;
mod character;
mod check;
mod collections;
mod data;
mod directives;
mod extensions;
mod fields;
mod freeze;
mod glossary;
mod graph;
mod keyframes;
mod layout;
mod locals;
mod lore;
mod manifest;
mod menu;
mod model;
mod particles;
mod project;
mod recording;
mod revisit;
mod screens;
mod shipping;
mod source;
mod stats;
mod table;
mod theme;
mod translation;

pub use crate::{
    assets::{AssetKind, AssetUse, Face, FileUse, Frames, NamedBy, Sprite, UnresolvedAsset},
    beats::{
        AnchorMatch, BeatAnchor, BeatInfo, BeatKind, BeatMark, HeldBeat, LabelBeats, MatchLevel,
        TracedBeat,
    },
    bundle::{BUNDLE_FORMAT, ProjectBundle},
    character::{
        Cast, Character, Dress, ExpressionSource, FaceCut, FaceSource, Facing, Layer, Offset,
        PsdSource, When,
    },
    check::{CheckReport, CollectionUses, RecordUse, UsedBy, check},
    collections::{
        Collection, CollectionSpec, Collections, Display, Record, RecordField, is_record_name,
        record_values,
    },
    directives::{DIRECTIVES_FILE, DirectiveFields},
    extensions::{
        ArgSpec, CallKind, CallSpec, Extensions, NamedResult, ReturnSpec, UI_PARTS, UiPart,
    },
    fields::{Control, FieldHint, FieldOption, FieldType, ItemSpec},
    freeze::{FrozenScene, freeze_ids},
    glossary::GlossaryEntry,
    graph::{Edge, EdgeKind, EndingRef, Node, NodeId, Scenery, StoryGraph},
    keyframes::{ANIMATIONS, Key, Keyframes, Rest, Tint},
    layout::{Layout, Spacing},
    lore::LoreEntry,
    manifest::{
        AudioSettings, CgGroup, FitMode, GallerySettings, LOCAL_PREFIX, Locales, Manifest,
        MusicInfo, PERSISTENT_PREFIX, SCHEMA_VERSION, StageSettings, TITLE_KEY, VariableDecl,
    },
    menu::{MENU_LANGUAGES, MenuText, MenuWords, menu_words, menus_speak},
    model::{ModelKind, ModelLook, ModelMotion, ModelSource, ModelState, MotionEnd, Slide},
    particles::{Particles, PieceShape},
    project::{
        EFFECT_UNIFORMS, LoadError, LoadedProject, MANIFEST_FILE, Project, Scene, THEME_FILE,
    },
    recording::VoiceLine,
    revisit::{Flowchart, FlowchartView, Replay},
    screens::{Anchor, ScreenLayout, ScreenPart},
    shipping::{ExportSettings, UpdateSettings},
    source::{MemorySource, ProjectSource, SourceError},
    stats::{Amount, CountUnit, LanguageAmount, SceneAmount, SpeakerAmount, Stats},
    table::{TextKind, TextRow, TextState},
    theme::{
        BoxImage, Boxes, DialogueLayout, DialoguePosition, FaceLayout, FaceSide, Hud, HudItem,
        HudPosition, MenuColors, PRESETS, ResolvedTheme, Sounds, TextGlow, TextOutline, TextShadow,
        Theme, ThemeTokens, Typography,
    },
    translation::{
        BeatText, EntryText, LANGUAGES, OptionText, Progress, TRANSLATION_VERSION, Translation,
        Unused, Words, is_language, language_name, translation_file,
    },
};

#[cfg(not(target_arch = "wasm32"))]
pub use crate::source::{DirSource, read_text, text_of};
