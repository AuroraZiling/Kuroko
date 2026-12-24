//! `characters/<id>.yaml` and name resolution.

use std::collections::BTreeMap;

use kuroko_script::{Code, Diagnostic};
use serde::{Deserialize, Serialize};

use crate::{
    assets::{RATE_IS, is_rate},
    data::DataFile,
    model::{ModelKind, ModelSource},
};

/// How many frames there are in a second where a card does not say.
pub(crate) const RATE: f64 = 12.0;
/// How many pictures a mouth or a blink has at most.
const STEPS: usize = 4;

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
    /// The pictures that lie over each other where an expression has none of its
    /// own, from the bottom up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<Layer>,
    /// The PSD file the layers came from, for it to be read again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub psd: Option<PsdSource>,
    /// The model they are played with instead of the pictures, wherever the
    /// player can show it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelSource>,
    /// The expressions, by key.
    #[serde(default)]
    pub expressions: BTreeMap<String, ExpressionSource>,
    /// What lies over the sprite while they speak: their mouth hardly open
    /// first, wide open last. `{expression}` stands for the expression where
    /// the pictures differ by it; one without a picture stays still.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mouth: Vec<String>,
    /// What lies over the sprite as they blink: their eyes half closed first,
    /// closed last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blink: Vec<String>,
    /// The face beside what they say; none is shown without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub face: Option<FaceSource>,
    /// Where a bubble points to on the sprite, from 0 at its left and top to 1:
    /// their mouth. The middle of the `face` without it, or else about where a
    /// face is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bubble_anchor: Option<(f64, f64)>,
    /// Whether every line of theirs is to have a voice: where the game finds
    /// voices by itself, the ones still to be recorded are then told.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub voiced: bool,
}

/// What the face beside the text is made of.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FaceSource {
    /// Pictures of their own: a path with `{expression}`, `{outfit}` and
    /// `{pose}` in it where they differ by those.
    Picture(String),
    /// A square of the sprite.
    Cut(FaceCut),
}

/// A square of a sprite.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FaceCut {
    /// The middle of the face, from 0 at the picture's left to 1 at its right.
    pub x: f64,
    /// The middle of the face, from 0 at the picture's top to 1 at its foot.
    pub y: f64,
    /// How high the square is, as a part of the picture's height.
    pub size: f64,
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

/// Where a character's pictures were drawn.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PsdSource {
    /// The file, from the project's folder.
    pub file: String,
    /// What layers of the file are called in the game, where that is not their
    /// name there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
}

/// One of the pictures that lie over each other.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "LayerCard", into = "LayerCard")]
pub struct Layer {
    /// Its project-relative path. `{expression}`, `{outfit}` and `{pose}` stand
    /// for those where it has a picture for each.
    pub image: String,
    /// Where its left and its top are on the lowest one, in pixels of that.
    /// Without it, it lies over all of it.
    pub offset: Offset,
    /// When it is there.
    pub when: When,
}

/// How far from the left and the top of the lowest layer another one is.
pub type Offset = Option<(i32, i32)>;

/// A layer as people write it: a path alone where that is all.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum LayerCard {
    Image(String),
    Placed {
        image: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        offset: Offset,
        #[serde(default, skip_serializing_if = "When::is_always")]
        when: When,
    },
}

impl From<LayerCard> for Layer {
    fn from(card: LayerCard) -> Self {
        match card {
            LayerCard::Image(image) => Self {
                image,
                ..Self::default()
            },
            LayerCard::Placed {
                image,
                offset,
                when,
            } => Self {
                image,
                offset,
                when,
            },
        }
    }
}

impl From<Layer> for LayerCard {
    fn from(layer: Layer) -> Self {
        let Layer {
            image,
            offset,
            when,
        } = layer;
        match offset.is_none() && when.is_always() {
            true => Self::Image(image),
            false => Self::Placed {
                image,
                offset,
                when,
            },
        }
    }
}

/// How a character has to look for a layer to be there: one of the names in
/// each list that has any.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct When {
    /// The expressions with it.
    #[serde(with = "names", skip_serializing_if = "Vec::is_empty")]
    pub expression: Vec<String>,
    /// The outfits with it.
    #[serde(with = "names", skip_serializing_if = "Vec::is_empty")]
    pub outfit: Vec<String>,
    /// The poses with it.
    #[serde(with = "names", skip_serializing_if = "Vec::is_empty")]
    pub pose: Vec<String>,
}

impl When {
    /// Whether it does not depend on anything.
    pub fn is_always(&self) -> bool {
        self.expression.is_empty() && self.outfit.is_empty() && self.pose.is_empty()
    }

    fn fits(&self, expression: &str, dress: Dress<'_>) -> bool {
        let one_of = |names: &[String], name: Option<&str>| {
            names.is_empty() || name.is_some_and(|name| names.iter().any(|known| known == name))
        };
        one_of(&self.expression, Some(expression))
            && one_of(&self.outfit, dress.outfit)
            && one_of(&self.pose, dress.pose)
    }
}

/// One name, or a list of them.
mod names {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Names {
        One(String),
        Many(Vec<String>),
    }

    pub(super) fn serialize<S: Serializer>(names: &[String], to: S) -> Result<S::Ok, S::Error> {
        match names {
            [one] => one.serialize(to),
            names => names.serialize(to),
        }
    }

    pub(super) fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Vec<String>, D::Error> {
        Ok(match Names::deserialize(from)? {
            Names::One(name) => vec![name],
            Names::Many(names) => names,
        })
    }
}

/// What an expression is drawn with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum ExpressionSource {
    /// Nothing of its own: the `layers` of the card, or its `model`.
    Card,
    /// One image.
    Image(String),
    /// Images stacked from bottom to top.
    Layers {
        /// The images.
        layers: Vec<Layer>,
    },
    /// Images that follow one another.
    Frames {
        /// Project-relative paths, in order.
        frames: Vec<String>,
        /// How many there are in a second; 12 without it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rate: Option<f64>,
        /// Whether the last one stays, rather than the first coming again.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        once: bool,
    },
    /// Art still to be made.
    Placeholder {
        /// What it should show.
        placeholder: String,
    },
}

impl ExpressionSource {
    /// The paths as the card has them: from bottom to top, or one after the
    /// other.
    pub fn paths(&self) -> Vec<&str> {
        match self {
            ExpressionSource::Image(path) => vec![path],
            ExpressionSource::Layers { layers } => {
                layers.iter().map(|layer| layer.image.as_str()).collect()
            }
            ExpressionSource::Frames { frames, .. } => frames.iter().map(String::as_str).collect(),
            ExpressionSource::Placeholder { .. } | ExpressionSource::Card => Vec::new(),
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
/// What stands for the expression in the path of a face.
const EXPRESSION: &str = "{expression}";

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
    pub fn picture(&self, path: &str, dress: Dress<'_>) -> String {
        let dress = self.dressed(dress);
        path.replace(OUTFIT, dress.outfit.unwrap_or_default())
            .replace(POSE, dress.pose.unwrap_or_default())
    }

    /// The file a face, a mouth or a blink at `path` is with this expression, in
    /// this dress.
    pub(crate) fn expression_picture(
        &self,
        path: &str,
        expression: &str,
        dress: Dress<'_>,
    ) -> String {
        self.picture(path, dress).replace(EXPRESSION, expression)
    }

    /// The files `expression` is stacked from in this dress, from the bottom up,
    /// and where each lies. Nothing for one that is no stack.
    pub fn stack(&self, expression: &str, dress: Dress<'_>) -> Vec<(String, Offset)> {
        let layers = match self.expressions.get(expression) {
            Some(ExpressionSource::Image(image)) => {
                return vec![(self.expression_picture(image, expression, dress), None)];
            }
            Some(ExpressionSource::Layers { layers }) => layers,
            Some(ExpressionSource::Card) => &self.layers,
            _ => return Vec::new(),
        };
        let dress = self.dressed(dress);
        let there = layers
            .iter()
            .filter(|layer| layer.when.fits(expression, dress));
        there
            .map(|layer| {
                let file = self.expression_picture(&layer.image, expression, dress);
                (file, layer.offset)
            })
            .collect()
    }

    /// Where a bubble with what they say points to on their sprite.
    pub fn bubble_point(&self) -> (f64, f64) {
        match (&self.bubble_anchor, &self.face) {
            (Some(point), _) => *point,
            // A little under the middle of a face is the mouth.
            (None, Some(FaceSource::Cut(cut))) => (cut.x, (cut.y + cut.size * 0.2).min(1.0)),
            (None, _) => (0.5, 0.16),
        }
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
        if let Some((x, y)) = self.bubble_anchor
            && (!(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y))
        {
            report(
                "bubble_anchor",
                "`bubble_anchor` is normalized: both values are between 0 and 1".to_owned(),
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
        match &self.face {
            Some(FaceSource::Cut(cut)) => {
                let on_picture = (0.0..=1.0).contains(&cut.x) && (0.0..=1.0).contains(&cut.y);
                if !on_picture || !(0.01..=1.0).contains(&cut.size) {
                    let message = "the middle of a `face` is between 0 and 1 of the picture, \
                                   and so is its `size`";
                    report("face", message.to_owned());
                }
            }
            Some(FaceSource::Picture(path)) => {
                let rest = path.replace(EXPRESSION, "");
                if let Some(problem) = self.wrong_path(&rest) {
                    report(
                        "face",
                        problem.replace("`{pose}`", "`{pose}`, `{expression}`"),
                    );
                }
            }
            None => {}
        }
        for (key, expression) in &self.expressions {
            if !is_id(key) {
                report(key, format!("`{key}` is not a valid expression key"));
            }
            match expression {
                ExpressionSource::Layers { layers } => {
                    for (at, problem) in self.wrong_layers(layers) {
                        report(at, problem);
                    }
                }
                _ => {
                    for path in expression.paths() {
                        if let Some(problem) = self.wrong_path(path) {
                            report(path, problem.to_owned());
                        }
                    }
                }
            }
            match expression {
                ExpressionSource::Layers { layers } if layers.is_empty() => {
                    report(key, format!("`{key}` has no layers"));
                }
                ExpressionSource::Card if self.layers.is_empty() && self.model.is_none() => {
                    let message = format!("`{key}` has no picture, and the card no `layers`");
                    report(key, message);
                }
                ExpressionSource::Frames { frames, .. } if frames.is_empty() => {
                    report(key, format!("`{key}` has no frames"));
                }
                ExpressionSource::Frames { rate, .. } if !rate.is_none_or(is_rate) => {
                    report("rate", RATE_IS.to_owned());
                }
                _ => {}
            }
        }
        for (at, problem) in self.wrong_layers(&self.layers) {
            report(at, problem);
        }
        for (at, problem) in self.wrong_model() {
            report(&at, problem);
        }
        for (what, paths) in [("mouth", &self.mouth), ("blink", &self.blink)] {
            if paths.len() > STEPS {
                report(what, format!("a `{what}` has at most {STEPS} pictures"));
            }
            for path in paths {
                if let Some(problem) = self.wrong_path(&path.replace(EXPRESSION, "")) {
                    let problem = problem.replace("`{pose}`", "`{pose}`, `{expression}`");
                    report(what, problem);
                }
            }
        }
    }
}

impl Character {
    /// The pictures of the mouth and of the blink for every expression and
    /// dress, each with its name, whether they are there or not. The ones of
    /// one path are together: it is enough for some of those to be there where
    /// they differ by the expression.
    pub(crate) fn steps(&self) -> Vec<(&'static str, bool, Vec<String>)> {
        let mut steps = Vec::new();
        for (what, paths) in [("mouth", &self.mouth), ("blink", &self.blink)] {
            for path in paths {
                let apart = path.contains(EXPRESSION);
                let mut files = Vec::new();
                for (key, source) in &self.expressions {
                    // Frames and what is still to be drawn have neither.
                    let still = matches!(
                        source,
                        ExpressionSource::Frames { .. } | ExpressionSource::Placeholder { .. }
                    );
                    for dress in self.dresses().filter(|_| !still) {
                        files.push(self.expression_picture(path, key, dress));
                    }
                }
                files.sort();
                files.dedup();
                steps.push((what, apart, files));
            }
        }
        steps
    }

    /// What is wrong with `layers`, each with what to look for in the card.
    fn wrong_layers<'a>(&self, layers: &'a [Layer]) -> Vec<(&'a str, String)> {
        let mut wrong = Vec::new();
        for (i, layer) in layers.iter().enumerate() {
            let at = layer.image.as_str();
            if let Some(problem) = self.wrong_path(&at.replace(EXPRESSION, "")) {
                wrong.push((at, problem.replace("`{pose}`", "`{pose}`, `{expression}`")));
            }
            if i == 0 && layer.offset.is_some() {
                let problem = "the others lie on the lowest layer: it has no `offset` itself";
                wrong.push((at, problem.to_owned()));
            }
            let When {
                expression,
                outfit,
                pose,
            } = &layer.when;
            let known = |name: &String| self.expressions.contains_key(name);
            let unknown = expression.iter().filter(|name| !known(name));
            let unknown = unknown.map(|name| ("expression", name));
            let outfits = outfit.iter().filter(|name| !self.outfits.contains(name));
            let poses = pose.iter().filter(|name| !self.poses.contains(name));
            let unknown = unknown
                .chain(outfits.map(|name| ("outfit", name)))
                .chain(poses.map(|name| ("pose", name)));
            wrong.extend(unknown.map(|(what, name)| {
                (
                    at,
                    format!("the card has no {what} `{name}` for this layer"),
                )
            }));
        }
        wrong
    }

    /// What is wrong with the model, each with what to look for in the card.
    fn wrong_model(&self) -> Vec<(String, String)> {
        let Some(model) = &self.model else {
            return Vec::new();
        };
        let mut wrong = Vec::new();
        let file = &model.file;
        if ModelKind::of(file).is_none() {
            let problem = format!(
                "`{file}` is no model: those of Inochi2D end with `.inp`, those of Live2D with \
                 `.model3.json` and those of Spine with `.skel` or `.json`"
            );
            wrong.push((file.clone(), problem));
        }
        for (what, name, look) in model.looks() {
            let known = match what {
                "expression" => self.expressions.contains_key(name),
                "pose" => self.poses.iter().any(|known| known == name),
                _ => self.outfits.iter().any(|known| known == name),
            };
            if !known {
                let problem = format!("the card has no {what} `{name}` for the model");
                wrong.push((name.to_owned(), problem));
            }
            if look.parameters.values().any(|value| !value.is_finite()) {
                let problem = format!("the parameters of `{name}` are numbers");
                wrong.push((name.to_owned(), problem));
            }
        }
        wrong
    }

    /// What is wrong with what stands for something else in the path of a
    /// picture.
    fn wrong_path(&self, path: &str) -> Option<&'static str> {
        let rest = path.replace(OUTFIT, "").replace(POSE, "");
        if path.contains(OUTFIT) && self.outfits.is_empty() {
            Some("`{outfit}` needs a list of `outfits`")
        } else if path.contains(POSE) && self.poses.is_empty() {
            Some("`{pose}` needs a list of `poses`")
        } else if rest.contains(['{', '}']) {
            Some("the path of a picture can have `{outfit}` and `{pose}`")
        } else {
            None
        }
    }
}

pub(crate) fn is_id(name: &str) -> bool {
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
