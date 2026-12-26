//! From asset keys to files, and the ledger of what is still missing.

use kuroko_script::{Code, Diagnostic, name_fits};
use serde::{Deserialize, Serialize};

use crate::{
    character::{Dress, ExpressionSource, FaceCut, FaceSource, Offset, RATE},
    data::DataFile,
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
    /// The face of an expression beside the text, keyed alike.
    Face,
    /// What a character is played with instead of pictures, keyed by the
    /// character.
    Model,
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
    /// The program of a transition between two backdrops.
    Transition,
    /// What falls and floats over the stage, and its pictures.
    Particle,
    /// The TSX or TypeScript module of an `@call` target.
    Module,
}

const IMAGES: &[&str] = &["png", "webp", "jpg", "jpeg"];
const SOUNDS: &[&str] = &["ogg", "mp3", "wav", "flac"];
const VIDEOS: &[&str] = &["mp4", "webm", "mov"];
const FONTS: &[&str] = &["ttf", "otf", "woff2", "woff"];
const MODELS: &[&str] = &["inp", "inx", "model3.json", "skel", "json"];
pub(crate) const PROP_FOLDER: &str = "assets/props/";
pub(crate) const PROP_SUFFIX: &str = ".yaml";

impl AssetKind {
    /// The name used in reports.
    pub fn as_str(self) -> &'static str {
        match self {
            AssetKind::Bg => "bg",
            AssetKind::Cg => "cg",
            AssetKind::Sprite => "sprite",
            AssetKind::Face => "face",
            AssetKind::Model => "model",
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
            AssetKind::Transition => "transition",
            AssetKind::Particle => "particle",
            AssetKind::Module => "module",
        }
    }

    /// The kind that reports call `name`.
    pub fn named(name: &str) -> Option<Self> {
        use AssetKind::*;
        let kinds = [
            Bg, Cg, Sprite, Face, Model, Prop, Bgm, Bgs, Se, Voice, Video, Mask, Font, Ui, Effect,
            Transition, Particle, Module,
        ];
        kinds.into_iter().find(|kind| kind.as_str() == name)
    }

    /// Where a key is looked for, in order.
    pub fn directories(self) -> &'static [&'static str] {
        match self {
            AssetKind::Bg => &["assets/bg/"],
            AssetKind::Cg => &["assets/cg/", "assets/bg/"],
            AssetKind::Sprite | AssetKind::Face => &["assets/chars/"],
            AssetKind::Model => &["assets/models/"],
            AssetKind::Prop => &[PROP_FOLDER],
            AssetKind::Bgm => &["assets/audio/bgm/"],
            AssetKind::Bgs => &["assets/audio/bgs/"],
            AssetKind::Se => &["assets/audio/se/"],
            AssetKind::Voice => &["assets/audio/voice/"],
            AssetKind::Video => &["assets/video/"],
            AssetKind::Mask => &["assets/masks/"],
            AssetKind::Font => &["assets/fonts/"],
            AssetKind::Ui => &["assets/ui/"],
            AssetKind::Effect => &["assets/effects/"],
            AssetKind::Transition => &["assets/transitions/"],
            AssetKind::Particle => &["assets/particles/"],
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
            | AssetKind::Face
            | AssetKind::Prop
            | AssetKind::Mask
            | AssetKind::Ui => IMAGES,
            AssetKind::Bgm | AssetKind::Bgs | AssetKind::Se | AssetKind::Voice => SOUNDS,
            AssetKind::Model => MODELS,
            AssetKind::Video => VIDEOS,
            AssetKind::Font => FONTS,
            AssetKind::Effect | AssetKind::Transition => &["wgsl"],
            AssetKind::Particle => &["yaml"],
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
    /// Where each layer lies on the lowest one; nothing where all of them lie
    /// over the whole of it.
    pub offsets: Vec<Offset>,
    /// The declared images that do not exist.
    pub missing: Vec<String>,
    /// What the placeholder should show.
    pub description: Option<String>,
    /// The pictures that follow one another, `layers` being the first of them.
    pub frames: Option<Frames>,
    /// What lies over the layers as they speak: the mouth hardly open first,
    /// wide open last.
    pub mouth: Vec<String>,
    /// What lies over the layers as they blink: the eyes half closed first,
    /// closed last.
    pub blink: Vec<String>,
}

/// Pictures that follow one another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Frames {
    /// Project-relative paths, in order.
    pub files: Vec<String>,
    /// How many there are in a second.
    pub rate: f64,
    /// Whether the last one stays, rather than the first coming again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub once: bool,
}

/// `assets/props/<key>.yaml`: a prop whose pictures follow one another.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct PropCard {
    /// In `assets/props/`, or project-relative.
    frames: Vec<String>,
    #[serde(default = "rate")]
    rate: f64,
    #[serde(default)]
    once: bool,
}

fn rate() -> f64 {
    RATE
}

/// How fast frames may follow one another.
pub(crate) fn is_rate(rate: f64) -> bool {
    (0.1..=60.0).contains(&rate)
}

/// Reads the card of a prop.
pub(crate) fn read_prop(file: &DataFile, diagnostics: &mut Vec<Diagnostic>) -> Option<Frames> {
    let card: PropCard = match file.yaml() {
        Ok(card) => card,
        Err(diagnostic) => {
            diagnostics.push(diagnostic);
            return None;
        }
    };
    let mut report = |key: &str, message: &str| {
        diagnostics.push(file.at_key(Code::Syntax, key, message));
    };
    if card.frames.is_empty() {
        report("frames", "a prop has at least one of its `frames`");
    }
    if !is_rate(card.rate) {
        report("rate", RATE_IS);
    }
    let folder = |frame: String| match frame.starts_with("assets/") {
        true => frame,
        false => format!("{PROP_FOLDER}{frame}"),
    };
    Some(Frames {
        files: card.frames.into_iter().map(folder).collect(),
        rate: card.rate.clamp(0.1, 60.0),
        once: card.once,
    })
}

/// What is wrong with a `rate` that is none.
pub(crate) const RATE_IS: &str = "`rate` is between 0.1 and 60 frames a second";

/// The face beside what a character says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Face {
    /// The images that exist, from bottom to top. Empty means a placeholder.
    pub layers: Vec<String>,
    /// Where each layer lies on the lowest one; nothing where all of them lie
    /// over the whole of it.
    pub offsets: Vec<Offset>,
    /// The part of them that is shown; all of it without one.
    pub cut: Option<FaceCut>,
    /// The declared images that do not exist.
    pub missing: Vec<String>,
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

/// How a place comes by the file it shows or plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedBy {
    /// Its name is written there.
    Word,
    /// A name with variables in it is, which can come to this one at run time.
    Pattern,
    /// A line is found its voice by the id it has.
    Line,
    /// The player looks for it by itself, as for the picture of the title
    /// screen.
    Player,
}

/// One place that comes to a file of the game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileUse {
    /// What the place asks for. An event picture can be found among the
    /// backgrounds.
    pub kind: AssetKind,
    /// What it asks for it by.
    pub key: String,
    /// How that leads to the file.
    pub by: NamedBy,
    /// Where it is; nothing where the player looks by itself.
    pub at: Option<AssetUse>,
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
    ///
    /// A prop whose pictures follow one another is the first of them.
    pub fn asset(&self, kind: AssetKind, key: &str) -> Option<&str> {
        let find = |path: &str| self.files.get(path).map(String::as_str);
        let key = kind.key(key);
        if kind == AssetKind::Prop
            && let Some(frames) = self.props.get(key)
        {
            return frames.files.iter().find_map(|file| find(file));
        }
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

    /// The pictures of the prop `key` that follow one another, those that are
    /// there.
    pub fn prop_frames(&self, key: &str) -> Option<Frames> {
        self.there(self.props.get(key)?)
    }

    /// `frames` without the files that do not exist, if any do.
    fn there(&self, frames: &Frames) -> Option<Frames> {
        let files = frames.files.iter();
        let files: Vec<_> = files
            .filter(|file| self.files.contains(*file))
            .cloned()
            .collect();
        (!files.is_empty()).then(|| Frames {
            files,
            ..frames.clone()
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
        if let ExpressionSource::Frames { frames, rate, once } = source {
            let files = frames.iter().map(|path| card.picture(path, dress));
            let all = Frames {
                files: files.collect(),
                rate: rate.unwrap_or(RATE).clamp(0.1, 60.0),
                once: *once,
            };
            let missing = all.files.iter().filter(|path| !self.files.contains(*path));
            let missing = missing.cloned().collect();
            let frames = self.there(&all);
            let first = frames.as_ref().map(|frames| frames.files[..1].to_vec());
            return Some(Sprite {
                layers: first.unwrap_or_default(),
                missing,
                frames,
                ..Sprite::default()
            });
        }
        // What this expression has no picture for stays still.
        let over = |paths: &[String]| {
            let paths = paths.iter();
            let paths = paths.map(|path| card.expression_picture(path, expression, dress));
            paths.filter(|path| self.files.contains(path)).collect()
        };
        let mut declared = card.stack(expression, dress);
        let base = declared.first().map(|(path, _)| path.clone());
        let missing = declared.extract_if(.., |(path, _)| !self.files.contains(path));
        let missing: Vec<_> = missing.map(|(path, _)| path).collect();
        // Without its base, a stack is a floating face: the placeholder reads better.
        if base.is_some_and(|base| missing.contains(&base)) {
            declared.clear();
        }
        let (layers, mut offsets): (Vec<_>, Vec<_>) = declared.into_iter().unzip();
        if offsets.iter().all(Option::is_none) {
            offsets.clear();
        }
        let (mouth, blink) = match layers.is_empty() {
            true => (Vec::new(), Vec::new()),
            false => (over(&card.mouth), over(&card.blink)),
        };
        Some(Sprite {
            layers,
            offsets,
            missing,
            mouth,
            blink,
            ..Sprite::default()
        })
    }

    /// The face of the character `id` with this expression, in this dress. `None`
    /// when their card has none.
    pub fn face(&self, id: &str, expression: &str, dress: Dress<'_>) -> Option<Face> {
        let card = self.cast.get(id)?;
        Some(match card.face.as_ref()? {
            FaceSource::Cut(cut) => {
                let sprite = self.sprite(id, expression, dress).unwrap_or_default();
                Face {
                    layers: sprite.layers,
                    offsets: sprite.offsets,
                    cut: Some(*cut),
                    missing: Vec::new(),
                }
            }
            FaceSource::Picture(path) => {
                let path = card.expression_picture(path, expression, dress);
                let there = self.files.contains(&path);
                let (layers, missing) = match there {
                    true => (vec![path], Vec::new()),
                    false => (Vec::new(), vec![path]),
                };
                Face {
                    layers,
                    offsets: Vec::new(),
                    cut: None,
                    missing,
                }
            }
        })
    }

    /// The key of the voice that the line `beat` of `scene` finds by itself, in
    /// `language` first and then in the language of the scripts. `None` where
    /// there is no file, or the game does not look for one.
    pub fn auto_voice(&self, scene: &str, beat: &str, language: Option<&str>) -> Option<String> {
        if !self.manifest.audio.auto_voice {
            return None;
        }
        let key = format!("{scene}/{beat}");
        let told = language.map(|language| format!("{language}/{key}"));
        let mut keys = told.into_iter().chain([key]);
        keys.find(|key| self.asset(AssetKind::Voice, key).is_some())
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
            if kind == AssetKind::Prop {
                let cards = self.props.keys().filter(|key| name_fits(name, key));
                keys.extend(cards.cloned());
                keys.sort();
            }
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
        let cards = self.props.keys().filter(move |_| kind == AssetKind::Prop);
        let named = self.files.iter().filter_map(move |file| {
            let directory = kind
                .directories()
                .iter()
                .find(|directory| file.starts_with(**directory))?;
            let (key, extension) = file[directory.len()..].rsplit_once('.')?;
            kind.extensions()
                .contains(&extension)
                .then(|| key.to_owned())
        });
        named.chain(cards.cloned())
    }

    /// The project's asset files.
    pub fn asset_files(&self) -> impl Iterator<Item = &str> {
        self.files
            .iter()
            .map(String::as_str)
            .filter(|file| file.starts_with("assets/"))
    }
}
