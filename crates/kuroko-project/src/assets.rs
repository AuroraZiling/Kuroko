//! From asset keys to files, and the ledger of what is still missing.

use kuroko_script::name_fits;
use serde::{Deserialize, Serialize};

use crate::{
    character::{Dress, ExpressionSource},
    project::Project,
};

/// What an asset is used for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
    /// A background.
    Bg,
    /// An event CG.
    Cg,
    /// A character's expression, keyed `<character>/<expression>`.
    Sprite,
    /// A thing on stage.
    Prop,
    /// Music.
    Bgm,
    /// Ambience.
    Bgs,
    /// A sound effect.
    Se,
    /// A voice clip.
    Voice,
    /// A video.
    Video,
    /// A grayscale picture a transition follows.
    Mask,
    /// A font the theme names.
    Font,
    /// A picture the theme draws a box with, or the game's icon.
    Ui,
    /// The program of a screen effect.
    Effect,
    /// The TSX or TypeScript module of an `@call` target.
    Module,
}

const IMAGES: &[&str] = &["png", "webp", "jpg", "jpeg"];
const SOUNDS: &[&str] = &["ogg", "mp3", "wav", "flac"];
const VIDEOS: &[&str] = &["mp4", "webm", "mov"];
const FONTS: &[&str] = &["ttf", "otf", "woff2", "woff"];

impl AssetKind {
    /// The name used in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            AssetKind::Bg => "bg",
            AssetKind::Cg => "cg",
            AssetKind::Sprite => "sprite",
            AssetKind::Prop => "prop",
            AssetKind::Bgm => "bgm",
            AssetKind::Bgs => "bgs",
            AssetKind::Se => "se",
            AssetKind::Voice => "voice",
            AssetKind::Video => "video",
            AssetKind::Mask => "mask",
            AssetKind::Font => "font",
            AssetKind::Ui => "ui",
            AssetKind::Effect => "effect",
            AssetKind::Module => "module",
        }
    }

    /// The kind that reports call `name`.
    pub fn named(name: &str) -> Option<Self> {
        use AssetKind::*;
        let kinds = [
            Bg, Cg, Sprite, Prop, Bgm, Bgs, Se, Voice, Video, Mask, Font, Ui, Effect, Module,
        ];
        kinds.into_iter().find(|kind| kind.as_str() == name)
    }

    /// Where a key is looked for, in order.
    pub fn directories(self) -> &'static [&'static str] {
        match self {
            AssetKind::Bg => &["assets/bg/"],
            AssetKind::Cg => &["assets/cg/", "assets/bg/"],
            AssetKind::Sprite => &["assets/chars/"],
            AssetKind::Prop => &["assets/props/"],
            AssetKind::Bgm => &["assets/audio/bgm/"],
            AssetKind::Bgs => &["assets/audio/bgs/"],
            AssetKind::Se => &["assets/audio/se/"],
            AssetKind::Voice => &["assets/audio/voice/"],
            AssetKind::Video => &["assets/video/"],
            AssetKind::Mask => &["assets/masks/"],
            AssetKind::Font => &["assets/fonts/"],
            AssetKind::Ui => &["assets/ui/"],
            AssetKind::Effect => &["assets/effects/"],
            AssetKind::Module => &["ui/"],
        }
    }

    /// The key that `written` means. A mask may be written with its folder
    /// and its format, as in `rule("masks/clock.png", 0.8s)`.
    pub fn key(self, written: &str) -> &str {
        if self != AssetKind::Mask || written.starts_with("assets/") {
            return written;
        }
        let key = written.strip_prefix("masks/").unwrap_or(written);
        let format = |extension: &&&str| key.ends_with(&format!(".{extension}"));
        let format = self.extensions().iter().find(format);
        format.map_or(key, |extension| &key[..key.len() - extension.len() - 1])
    }

    /// The formats a file may have, the preferred one first.
    pub fn extensions(self) -> &'static [&'static str] {
        match self {
            AssetKind::Bg
            | AssetKind::Cg
            | AssetKind::Sprite
            | AssetKind::Prop
            | AssetKind::Mask
            | AssetKind::Ui => IMAGES,
            AssetKind::Bgm | AssetKind::Bgs | AssetKind::Se | AssetKind::Voice => SOUNDS,
            AssetKind::Video => VIDEOS,
            AssetKind::Font => FONTS,
            AssetKind::Effect => &["wgsl"],
            AssetKind::Module => &["tsx", "ts"],
        }
    }
}

/// What a character's expression is drawn with.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sprite {
    /// The images that exist, from bottom to top. Empty means the sprite is
    /// drawn as a placeholder.
    pub layers: Vec<String>,
    /// The declared images that do not exist.
    pub missing: Vec<String>,
    /// What the placeholder should show.
    pub description: Option<String>,
}

/// One place that refers to an asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetUse {
    /// Project-relative path.
    pub file: String,
    /// 1-based line.
    pub line: u32,
    /// 1-based column.
    pub col: u32,
}

/// An asset the project refers to and does not have.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnresolvedAsset {
    /// What it is for.
    pub kind: AssetKind,
    /// The key scripts use.
    pub key: String,
    /// What it should show, from the script or the character's card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The files that would resolve it.
    pub expected: Vec<String>,
    /// Every reference.
    pub refs: Vec<AssetUse>,
}

impl Project {
    /// The file an asset key names: a file of the kind's directory with any
    /// of its formats, or a project-relative path. Names are case-sensitive
    /// on every system, as they are on the web.
    pub fn asset(&self, kind: AssetKind, key: &str) -> Option<&str> {
        let find = |path: &str| self.files.get(path).map(String::as_str);
        let key = kind.key(key);
        find(key)
            .filter(|_| key.starts_with("assets/"))
            .or_else(|| {
                kind.directories().iter().find_map(|directory| {
                    let path = format!("{directory}{key}");
                    let has_extension = path
                        .rsplit_once('.')
                        .is_some_and(|(_, extension)| kind.extensions().contains(&extension));
                    if has_extension && let Some(found) = find(&path) {
                        return Some(found);
                    }
                    kind.extensions()
                        .iter()
                        .find_map(|extension| find(&format!("{path}.{extension}")))
                })
            })
    }

    /// Where a missing asset is looked for first.
    pub fn expected_path(kind: AssetKind, key: &str) -> String {
        let key = kind.key(key);
        if key.starts_with("assets/") {
            return key.to_owned();
        }
        let named = |extension: &&&str| key.ends_with(&format!(".{extension}"));
        if kind.extensions().iter().any(|extension| named(&extension)) {
            return format!("{}{key}", kind.directories()[0]);
        }
        format!("{}{key}.{}", kind.directories()[0], kind.extensions()[0])
    }

    /// What `expression` of the character `id` is drawn with in this dress, or
    /// `None` when the character's card does not have it.
    pub fn sprite(&self, id: &str, expression: &str, dress: Dress<'_>) -> Option<Sprite> {
        let card = self.cast.get(id)?;
        let source = card.expressions.get(expression)?;
        if let ExpressionSource::Placeholder { placeholder } = source {
            return Some(Sprite {
                description: Some(placeholder.clone()),
                ..Sprite::default()
            });
        }
        let declared = source.paths().iter().map(|path| card.picture(path, dress));
        let declared: Vec<_> = declared.collect();
        let (mut layers, missing): (Vec<_>, Vec<_>) = declared
            .iter()
            .cloned()
            .partition(|path| self.files.contains(path));
        // Without its base, a stack is a floating face: the placeholder reads better.
        if declared.first().is_some_and(|base| missing.contains(base)) {
            layers.clear();
        }
        Some(Sprite {
            layers,
            missing,
            description: None,
        })
    }

    /// The keys of the files that `name`, which has variables in it, can mean.
    pub fn asset_choices(&self, kind: AssetKind, name: &str) -> Vec<String> {
        let name = kind.key(name);
        if name.starts_with("assets/") {
            let files = self.files.iter().filter(|file| name_fits(name, file));
            return files.cloned().collect();
        }
        // As with a plain key, the first folder that has it has the say.
        let choices = kind.directories().iter().map(|directory| {
            let keys = self.files.iter().filter_map(|file| {
                let (key, extension) = file.strip_prefix(directory)?.rsplit_once('.')?;
                let fits = kind.extensions().contains(&extension) && name_fits(name, key);
                fits.then(|| key.to_owned())
            });
            let mut keys: Vec<_> = keys.collect();
            keys.dedup();
            keys
        });
        choices
            .into_iter()
            .find(|keys| !keys.is_empty())
            .unwrap_or_default()
    }

    /// The keys that name the files of a kind.
    pub fn asset_keys(&self, kind: AssetKind) -> impl Iterator<Item = String> + '_ {
        self.files.iter().filter_map(move |file| {
            let directory = kind
                .directories()
                .iter()
                .find(|directory| file.starts_with(**directory))?;
            let (key, extension) = file[directory.len()..].rsplit_once('.')?;
            kind.extensions()
                .contains(&extension)
                .then(|| key.to_owned())
        })
    }

    /// The project's asset files.
    pub fn asset_files(&self) -> impl Iterator<Item = &str> {
        self.files
            .iter()
            .map(String::as_str)
            .filter(|file| file.starts_with("assets/"))
    }
}
