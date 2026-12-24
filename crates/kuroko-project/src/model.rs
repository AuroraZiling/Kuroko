//! Models that characters are played with instead of pictures.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{character::Dress, project::Project};

/// What a model was made with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelKind {
    /// Inochi2D, which every player can show.
    Inochi2d,
    /// Live2D, which needs a player that was built with its library.
    Live2d,
    /// Spine, which needs a player that was built with its runtime.
    Spine,
}

impl ModelKind {
    /// The kind of the model in this file, going by its name.
    pub fn of(file: &str) -> Option<Self> {
        let file = file.to_lowercase();
        let ends = |ends: &[&str]| ends.iter().any(|end| file.ends_with(end));
        if ends(&[".inp", ".inx"]) {
            Some(Self::Inochi2d)
        } else if ends(&[".model3.json"]) {
            Some(Self::Live2d)
        } else if ends(&[".skel", ".json"]) {
            Some(Self::Spine)
        } else {
            None
        }
    }

    /// The name people know it by.
    pub fn name(self) -> &'static str {
        match self {
            Self::Inochi2d => "Inochi2D",
            Self::Live2d => "Live2D",
            Self::Spine => "Spine",
        }
    }

    /// Whether every player can show it. For the others, the pictures of the
    /// card are there where it cannot.
    pub fn is_everywhere(self) -> bool {
        self == Self::Inochi2d
    }
}

/// The model a character is played with, and what it does when.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSource {
    /// The file, from the project's folder. What belongs to it is in the same
    /// folder.
    pub file: String,
    /// The motion it goes on with as long as nothing else is to be done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<String>,
    /// What each expression does. One that is not here has the motion or the
    /// expression of the model that is called the same.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub expressions: BTreeMap<String, ModelLook>,
    /// What each pose does.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub poses: BTreeMap<String, ModelLook>,
    /// What each outfit does.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outfits: BTreeMap<String, ModelLook>,
    /// What opens the mouth. Found by the names of the parameters without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mouth: Vec<Slide>,
    /// What closes the eyes. Found by the names of the parameters without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blink: Vec<Slide>,
}

/// What a model does for an expression, a pose or an outfit.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "LookCard", into = "LookCard")]
pub struct ModelLook {
    /// A motion of the model, or one of its expressions.
    pub motion: Option<String>,
    /// What comes after the motion.
    pub end: MotionEnd,
    /// What its parameters are as long as it looks like this.
    pub parameters: BTreeMap<String, f64>,
    /// What it wears.
    pub skin: Option<String>,
}

/// What comes after a motion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MotionEnd {
    /// The model goes back to what it does otherwise.
    #[default]
    Rest,
    /// It stays as the motion left it.
    Stay,
    /// The motion begins again.
    Repeat,
}

impl MotionEnd {
    fn is_rest(&self) -> bool {
        *self == Self::Rest
    }
}

/// A look as people write it: the name of a motion where that is all.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum LookCard {
    Motion(String),
    Look {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        motion: Option<String>,
        #[serde(default, skip_serializing_if = "MotionEnd::is_rest")]
        end: MotionEnd,
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        parameters: BTreeMap<String, f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skin: Option<String>,
    },
}

impl From<LookCard> for ModelLook {
    fn from(card: LookCard) -> Self {
        match card {
            LookCard::Motion(motion) => Self {
                motion: Some(motion),
                ..Self::default()
            },
            LookCard::Look {
                motion,
                end,
                parameters,
                skin,
            } => Self {
                motion,
                end,
                parameters,
                skin,
            },
        }
    }
}

impl From<ModelLook> for LookCard {
    fn from(look: ModelLook) -> Self {
        match look {
            ModelLook {
                motion: Some(motion),
                end: MotionEnd::Rest,
                parameters,
                skin: None,
            } if parameters.is_empty() => Self::Motion(motion),
            ModelLook {
                motion,
                end,
                parameters,
                skin,
            } => Self::Look {
                motion,
                end,
                parameters,
                skin,
            },
        }
    }
}

/// A parameter that goes from one value to another: a mouth from closed to
/// open, or an eye from open to closed.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(from = "SlideCard", into = "SlideCard")]
pub struct Slide {
    /// Its name.
    pub parameter: String,
    /// The first value; what the model has at rest without it.
    pub from: Option<f64>,
    /// The last value; the end of its range that is farther without it.
    pub to: Option<f64>,
}

/// A slide as people write it: the name of the parameter where that is all.
#[derive(Clone, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum SlideCard {
    Parameter(String),
    Slide {
        parameter: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<f64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<f64>,
    },
}

impl From<SlideCard> for Slide {
    fn from(card: SlideCard) -> Self {
        match card {
            SlideCard::Parameter(parameter) => Self {
                parameter,
                ..Self::default()
            },
            SlideCard::Slide {
                parameter,
                from,
                to,
            } => Self {
                parameter,
                from,
                to,
            },
        }
    }
}

impl From<Slide> for SlideCard {
    fn from(slide: Slide) -> Self {
        match slide {
            Slide {
                parameter,
                from: None,
                to: None,
            } => Self::Parameter(parameter),
            Slide {
                parameter,
                from,
                to,
            } => Self::Slide {
                parameter,
                from,
                to,
            },
        }
    }
}

/// A model and what it does, for one look of a character.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelState {
    /// Its file.
    pub file: String,
    /// The motion it goes on with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle: Option<String>,
    /// What it does over that, one over the other.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub motions: Vec<ModelMotion>,
    /// What its parameters are.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, f64>,
    /// What it wears.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skin: Option<String>,
    /// What opens its mouth, where the card says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mouth: Vec<Slide>,
    /// What closes its eyes, where the card says.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blink: Vec<Slide>,
}

/// Something a model does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelMotion {
    /// The name of a motion, or of an expression of the model.
    pub name: String,
    /// What comes after it.
    #[serde(default, skip_serializing_if = "MotionEnd::is_rest")]
    pub end: MotionEnd,
}

impl ModelSource {
    /// Every look it has, with what each is for and its name on the card.
    pub fn looks(&self) -> impl Iterator<Item = (&'static str, &str, &ModelLook)> {
        let all = [
            ("expression", &self.expressions),
            ("pose", &self.poses),
            ("outfit", &self.outfits),
        ];
        all.into_iter().flat_map(|(what, looks)| {
            looks
                .iter()
                .map(move |(name, look)| (what, &name[..], look))
        })
    }

    /// What it does with this expression, in this dress.
    fn state(&self, expression: &str, dress: Dress<'_>) -> ModelState {
        let mut state = ModelState {
            file: self.file.clone(),
            idle: self.idle.clone(),
            mouth: self.mouth.clone(),
            blink: self.blink.clone(),
            ..ModelState::default()
        };
        let outfit = dress.outfit.and_then(|name| self.outfits.get(name));
        let pose = dress.pose.and_then(|name| self.poses.get(name));
        let face = self.expressions.get(expression);
        // What the face does counts over how they stand.
        for look in [outfit, pose, face].into_iter().flatten() {
            state
                .motions
                .extend(look.motion.clone().map(|name| ModelMotion {
                    name,
                    end: look.end,
                }));
            let parameters = look.parameters.iter();
            let parameters = parameters.map(|(name, value)| (name.clone(), *value));
            state.parameters.extend(parameters);
            state.skin = look.skin.clone().or(state.skin);
        }
        if face.is_none() {
            state.motions.push(ModelMotion {
                name: expression.to_owned(),
                end: MotionEnd::Rest,
            });
        }
        state
    }
}

impl Project {
    /// The model the character `id` is played with, and what it does with this
    /// expression, in this dress. `None` without one, or where its file is not
    /// there.
    pub fn model(&self, id: &str, expression: &str, dress: Dress<'_>) -> Option<ModelState> {
        let card = self.cast.get(id)?;
        let model = card.model.as_ref()?;
        let there = self.files.contains(&model.file) && ModelKind::of(&model.file).is_some();
        there.then(|| model.state(expression, card.dressed(dress)))
    }

    /// The files that belong to the model in `file`: itself, and where one is
    /// made of several, all that are in its folder.
    pub fn model_files(&self, file: &str) -> Vec<&str> {
        let folder = match (ModelKind::of(file), file.rsplit_once('/')) {
            (Some(kind), Some((folder, _))) if !kind.is_everywhere() => format!("{folder}/"),
            _ => {
                let own = self.files.get(file);
                return own.map(String::as_str).into_iter().collect();
            }
        };
        let files = self.files.iter().map(String::as_str);
        files.filter(|file| file.starts_with(&folder)).collect()
    }
}
