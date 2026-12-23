//! `characters/<id>.yaml` and name resolution.

use std::collections::BTreeMap;

use kuroko_script::{Code, Diagnostic};
use serde::{Deserialize, Serialize};

use crate::data::DataFile;

/// Which way a sprite looks as drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Facing {
    /// Towards the left of the stage.
    Left,
    /// Towards the right of the stage.
    #[default]
    Right,
}

/// A character's card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// The id scripts refer to; the file is named after it.
    pub id: String,
    /// The name shown on the nameplate.
    pub name: String,
    /// Other names scripts may use.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// The nameplate's color, `#rrggbb`.
    #[serde(default = "default_color")]
    pub theme_color: String,
    /// A factor on the volume of the character's voice.
    #[serde(default = "one")]
    pub voice_gain: f64,
    /// Which way the sprites look.
    #[serde(default)]
    pub facing: Facing,
    /// The point of the sprite placed at a stage position, normalized.
    #[serde(default = "bottom_center")]
    pub anchor: (f64, f64),
    /// The sprites' scale.
    #[serde(default = "one")]
    pub default_scale: f64,
    /// Notes for writers and agents; never shown to players.
    #[serde(default)]
    pub profile: String,
    /// What they can wear; the first is worn until a script changes it. Where
    /// the path of a picture has `{outfit}`, the name stands there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outfits: Vec<String>,
    /// How they can stand; the first is how they come on. Where the path of a
    /// picture has `{pose}`, the name stands there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub poses: Vec<String>,
    /// The expressions, by key.
    #[serde(default)]
    pub expressions: BTreeMap<String, ExpressionSource>,
}

fn default_color() -> String {
    "#94a3b8".to_owned()
}

fn one() -> f64 {
    1.0
}

fn bottom_center() -> (f64, f64) {
    (0.5, 1.0)
}

/// What an expression is drawn with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum ExpressionSource {
    /// One image.
    Image(String),
    /// Images stacked from bottom to top.
    Layers {
        /// Project-relative paths.
        layers: Vec<String>,
    },
    /// Art still to be made.
    Placeholder {
        /// What it should show.
        placeholder: String,
    },
}

impl ExpressionSource {
    /// The paths as the card has them, from bottom to top.
    pub fn paths(&self) -> &[String] {
        match self {
            ExpressionSource::Image(path) => std::slice::from_ref(path),
            ExpressionSource::Layers { layers } => layers,
            ExpressionSource::Placeholder { .. } => &[],
        }
    }
}

/// What a character wears and how they stand. `None` is the first the card
/// has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dress<'a> {
    /// The outfit.
    pub outfit: Option<&'a str>,
    /// The pose.
    pub pose: Option<&'a str>,
}

/// What stands for the outfit in the path of a picture.
const OUTFIT: &str = "{outfit}";
/// What stands for the pose in the path of a picture.
const POSE: &str = "{pose}";

impl Character {
    /// `dress`, with what the card has first where it says nothing.
    pub fn dressed<'a>(&'a self, dress: Dress<'a>) -> Dress<'a> {
        let first = |names: &'a [String]| names.first().map(String::as_str);
        Dress {
            outfit: dress.outfit.or_else(|| first(&self.outfits)),
            pose: dress.pose.or_else(|| first(&self.poses)),
        }
    }

    /// Every way the card dresses them, the one they come on with first.
    pub fn dresses(&self) -> impl Iterator<Item = Dress<'_>> {
        let outfits = self.outfits.len().max(1);
        let poses = self.poses.len().max(1);
        (0..outfits * poses).map(move |i| Dress {
            outfit: self.outfits.get(i / poses).map(String::as_str),
            pose: self.poses.get(i % poses).map(String::as_str),
        })
    }

    /// The file `path` of the card is in this dress.
    pub(crate) fn picture(&self, path: &str, dress: Dress<'_>) -> String {
        let dress = self.dressed(dress);
        path.replace(OUTFIT, dress.outfit.unwrap_or_default())
            .replace(POSE, dress.pose.unwrap_or_default())
    }

    /// Reads the card in `text`, the content of `file`.
    pub fn parse(file: &str, text: &str) -> Result<Self, Diagnostic> {
        DataFile::new(file, text.to_owned()).yaml()
    }

    /// The expression shown when a script names none: `normal`, else the
    /// first by name.
    pub fn default_expression(&self) -> Option<&str> {
        match self.expressions.contains_key("normal") {
            true => Some("normal"),
            false => self.expressions.keys().next().map(String::as_str),
        }
    }

    pub(crate) fn validate(&self, file: &DataFile, diagnostics: &mut Vec<Diagnostic>) {
        let mut report = |key: &str, message: String| {
            diagnostics.push(file.at_key(Code::Syntax, key, message));
        };
        let stem = file
            .path
            .rsplit('/')
            .next()
            .and_then(|name| name.rsplit_once('.'));
        if stem.is_none_or(|(stem, _)| stem != self.id) {
            report(
                "id",
                format!("the file of character `{0}` is named `{0}.yaml`", self.id),
            );
        }
        if !is_hex_color(&self.theme_color) {
            report(
                "theme_color",
                format!("`{}` is not a `#rrggbb` color", self.theme_color),
            );
        }
        if !(0.0..=4.0).contains(&self.voice_gain) {
            report("voice_gain", "`voice_gain` is between 0 and 4".to_owned());
        }
        if !(0.01..=10.0).contains(&self.default_scale) {
            report(
                "default_scale",
                "`default_scale` is between 0.01 and 10".to_owned(),
            );
        }
        let (x, y) = self.anchor;
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            report(
                "anchor",
                "`anchor` is normalized: both values are between 0 and 1".to_owned(),
            );
        }
        for (what, names) in [("outfit", &self.outfits), ("pose", &self.poses)] {
            for (i, name) in names.iter().enumerate() {
                if !is_id(name) {
                    report(name, format!("`{name}` is not a valid {what} name"));
                }
                if names[..i].contains(name) {
                    report(name, format!("the {what} `{name}` is listed twice"));
                }
            }
        }
        for (key, expression) in &self.expressions {
            if !is_id(key) {
                report(key, format!("`{key}` is not a valid expression key"));
            }
            for path in expression.paths() {
                let rest = path.replace(OUTFIT, "").replace(POSE, "");
                let problem = if path.contains(OUTFIT) && self.outfits.is_empty() {
                    "`{outfit}` needs a list of `outfits`"
                } else if path.contains(POSE) && self.poses.is_empty() {
                    "`{pose}` needs a list of `poses`"
                } else if rest.contains(['{', '}']) {
                    "the path of a picture can have `{outfit}` and `{pose}`"
                } else {
                    continue;
                };
                report(path, problem.to_owned());
            }
            if matches!(expression, ExpressionSource::Layers { layers } if layers.is_empty()) {
                report(key, format!("`{key}` has no layers"));
            }
        }
    }
}

fn is_id(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub(crate) fn is_hex_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 3 | 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
    })
}

/// Every character, found by id, name or alias.
#[derive(Debug, Clone, Default)]
pub struct Cast {
    characters: BTreeMap<String, Character>,
    names: BTreeMap<String, String>,
}

impl Cast {
    /// Adds a character; the names already taken by another one are returned.
    pub(crate) fn insert(&mut self, character: Character) -> Vec<(String, String)> {
        let mut taken = Vec::new();
        let names = [&character.id, &character.name]
            .into_iter()
            .chain(&character.aliases);
        for name in names {
            match self.names.get(name) {
                Some(owner) if *owner != character.id => {
                    taken.push((name.clone(), owner.clone()));
                }
                Some(_) => {}
                None => {
                    self.names.insert(name.clone(), character.id.clone());
                }
            }
        }
        self.characters.insert(character.id.clone(), character);
        taken
    }

    /// The character with this id.
    pub fn get(&self, id: &str) -> Option<&Character> {
        self.characters.get(id)
    }

    /// The character `name` means: an id, a name or an alias.
    pub fn resolve(&self, name: &str) -> Option<&Character> {
        self.names.get(name).and_then(|id| self.characters.get(id))
    }

    /// Every character, by id.
    pub fn iter(&self) -> impl Iterator<Item = &Character> {
        self.characters.values()
    }

    /// Every id, name and alias.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.names.keys().map(String::as_str)
    }
}
