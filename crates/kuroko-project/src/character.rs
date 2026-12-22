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

impl Character {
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
        for (key, expression) in &self.expressions {
            if !key
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
            {
                report(key, format!("`{key}` is not a valid expression key"));
            }
            if matches!(expression, ExpressionSource::Layers { layers } if layers.is_empty()) {
                report(key, format!("`{key}` has no layers"));
            }
        }
    }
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
