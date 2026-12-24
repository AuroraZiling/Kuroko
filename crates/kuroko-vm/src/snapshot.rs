//! The stage as a renderer sees it.

use kuroko_project::{
    AssetKind, Character, Dress, Facing, FitMode, Frames, Keyframes, ModelState, Offset, Project,
    Tint,
};
use kuroko_script::ast::{Placement, Slot};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{
    audio::AudioCommand,
    stage::{
        Blend, Camera, CharacterState, LookState, PropState, StageState, is_one, is_zero, one,
    },
};

/// How tall a sprite of scale 1 is drawn, against the stage.
const SPRITE_HEIGHT: f64 = 0.9;
/// Where the middle of a prop in a slot is: over the dialogue box.
const PROP_Y: f64 = 0.4;
/// Where a prop is that a script gives no place.
pub(crate) const PROP_PLACE: Placement = Placement::Slot(Slot::Center);
/// How tall a prop is that a script gives no size, against the stage.
pub(crate) const PROP_SIZE: f64 = 0.3;

/// How much larger the speaker is drawn.
const SPEAKER_SCALE: f64 = 1.02;

/// The settled stage. Two backends given the same snapshot show the same
/// picture: formation, speaker focus and placeholders are decided here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageSnapshot {
    /// The stage's logical width.
    pub width: u32,
    /// The stage's logical height.
    pub height: u32,
    /// How the stage fits a window of another shape.
    pub fit_mode: FitMode,
    /// The background, or the CG over it.
    pub backdrop: Option<Backdrop>,
    /// A looping video over the background.
    pub video: Option<VideoSnapshot>,
    /// The characters, in the order they came on; `z` tells which is in front.
    pub characters: Vec<CharacterSnapshot>,
    /// The props, in the order they came on, drawn as characters are. `z`
    /// counts both.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub props: Vec<CharacterSnapshot>,
    /// The camera.
    pub camera: Camera,
    /// What repeats on the camera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_animation: Option<AnimationSnapshot>,
    /// Lasting screen effects, by name.
    pub effects: Vec<EffectSnapshot>,
}

impl CharacterSnapshot {
    /// What a placeholder calls the picture that is missing: the expression,
    /// the outfit and the pose.
    pub fn look(&self) -> String {
        let parts = [
            Some(&self.expression),
            self.outfit.as_ref(),
            self.pose.as_ref(),
        ];
        let parts: Vec<_> = parts.into_iter().flatten().map(String::as_str).collect();
        parts.join(" · ")
    }
}

impl StageSnapshot {
    /// The characters and the props.
    pub fn sprites(&self) -> impl Iterator<Item = &CharacterSnapshot> {
        self.characters.iter().chain(&self.props)
    }
}

/// The image behind the characters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Backdrop {
    /// [`AssetKind::Bg`] or [`AssetKind::Cg`].
    pub kind: AssetKind,
    /// The key scripts use.
    pub key: String,
    /// What it should show, for the placeholder.
    pub description: Option<String>,
    /// The file; without one a placeholder card stands in.
    pub path: Option<String>,
}

/// A looping video.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoSnapshot {
    /// The key scripts use.
    pub key: String,
    /// The file; without one a placeholder card stands in.
    pub path: Option<String>,
}

/// A character or a prop, ready to be drawn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterSnapshot {
    /// The character's id, or `prop:` and the key.
    pub id: String,
    /// Whether it is a prop. Its name is its key, and it has no expression.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub prop: bool,
    /// The character's name.
    pub name: String,
    /// The character's color.
    pub color: String,
    /// The expression shown.
    pub expression: String,
    /// What they wear, when their card has outfits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outfit: Option<String>,
    /// How they stand, when their card has poses.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<String>,
    /// The images, from bottom to top; none means a placeholder.
    pub layers: Vec<String>,
    /// Where the left and the top of each are on the lowest one, in pixels of
    /// that; `None` for one that lies over the whole. Empty when all do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<Offset>,
    /// What the placeholder should show.
    pub placeholder: Option<String>,
    /// Which way the sprite looks as drawn.
    pub facing: Facing,
    /// Where the anchor is on stage, from 0 to 1.
    pub x: f64,
    /// Where the anchor is on stage, from 0 to 1.
    pub y: f64,
    /// The point of the sprite at `x`, from 0 to 1.
    pub anchor_x: f64,
    /// The point of the sprite at `y`, from 0 to 1.
    pub anchor_y: f64,
    /// The scale, every factor included.
    pub scale: f64,
    /// Whether the sprite is mirrored.
    pub flip: bool,
    /// The drawing order, from 0 at the back.
    pub z: usize,
    /// 1 for full light; less while someone else speaks.
    pub brightness: f64,
    /// Whether it is the character's line.
    pub speaking: bool,
    /// How far it is turned about its anchor, in degrees; clockwise is positive.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rotate: f64,
    /// From 0 to 1.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub opacity: f64,
    /// What its colors are multiplied by.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tint: Option<Tint>,
    /// How it lies over what is behind it.
    #[serde(default, skip_serializing_if = "Blend::is_normal")]
    pub blend: Blend,
    /// Lasting effects on it alone, by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<EffectSnapshot>,
    /// What repeats on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<AnimationSnapshot>,
    /// The pictures that follow one another; `layers` is the first of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frames: Option<Frames>,
    /// What lies over the layers as they speak: the mouth hardly open first,
    /// wide open last. When it opens is for the renderer to say.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mouth: Vec<String>,
    /// What lies over the layers as they blink: the eyes half closed first,
    /// closed last.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blink: Vec<String>,
    /// The model that is there instead of the pictures, where the renderer can
    /// show it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelState>,
}

/// An animation that repeats.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnimationSnapshot {
    /// Its name. One that has it already goes on where it is.
    pub name: String,
    /// What it does.
    pub keyframes: Keyframes,
}

/// A lasting screen effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectSnapshot {
    /// Its name.
    pub name: String,
    /// From 0 to 1.
    pub intensity: f64,
}

/// One step of staging.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageFrame {
    /// The stage once the step is done.
    pub snapshot: StageSnapshot,
    /// How the changes are animated. A position that changed without a cue
    /// moves gently.
    pub cues: Vec<StageCue>,
    /// What the audio layer does at the start of the step.
    pub audio: Vec<AudioCommand>,
    /// How long until the next step may start, in milliseconds.
    pub hold_ms: u32,
}

/// How one change of the stage is animated.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cue", rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum StageCue {
    /// The backdrop changes.
    Backdrop {
        transition: String,
        /// The picture a `rule` follows; without its file it is a dissolve.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mask: Option<String>,
        duration_ms: u32,
    },
    /// A character or a prop comes on.
    Enter {
        character: String,
        animation: String,
        duration_ms: u32,
    },
    /// A character or a prop, no longer in the snapshot, leaves.
    Exit {
        character: Box<CharacterSnapshot>,
        animation: String,
        duration_ms: u32,
    },
    /// A character or a prop moves or changes size.
    Move {
        character: String,
        duration_ms: u32,
        ease: String,
    },
    /// An animation plays once. The snapshot has where it ends.
    ///
    /// Places, sizes and angles are against that end, so the last keys change
    /// nothing. The opacity and the tint are what they are at each time, with
    /// what they were before in them.
    Animate {
        /// The id of a character or a prop, or `camera`.
        on: String,
        keyframes: Keyframes,
    },
    /// The camera moves.
    Camera { duration_ms: u32 },
    /// The camera shakes and comes to rest.
    Shake { intensity: f64, duration_ms: u32 },
    /// A lasting effect comes in or goes away.
    Effect {
        name: String,
        /// The id of the character or the prop it is on, if on one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        duration_ms: u32,
    },
    /// An effect that is over by itself.
    Burst {
        name: String,
        /// The id of the character or the prop it is on, if on one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<String>,
        intensity: f64,
        duration_ms: u32,
    },
}

pub(crate) fn snapshot(project: &Project, stage: &StageState) -> StageSnapshot {
    let settings = &project.manifest.stage;
    let (kind, image) = match &stage.cg {
        Some(cg) => (AssetKind::Cg, Some(cg)),
        None => (AssetKind::Bg, stage.background.as_ref()),
    };
    let path = |kind, key: &str| project.asset(kind, key).map(str::to_owned);
    let (characters, props) = sprites(project, stage);
    StageSnapshot {
        width: settings.width,
        height: settings.height,
        fit_mode: settings.fit_mode,
        backdrop: image.map(|image| Backdrop {
            kind,
            key: image.key.clone(),
            description: image.description.clone(),
            path: path(kind, &image.key),
        }),
        video: stage.video.as_ref().map(|video| VideoSnapshot {
            key: video.key.clone(),
            path: path(AssetKind::Video, &video.key),
        }),
        characters,
        props,
        camera: stage.camera,
        camera_animation: repeating(project, stage.camera_animation.as_deref()),
        effects: effects(&stage.effects),
    }
}

fn effects(effects: &BTreeMap<String, f64>) -> Vec<EffectSnapshot> {
    let effect = |(name, intensity): (&String, &f64)| EffectSnapshot {
        name: name.clone(),
        intensity: *intensity,
    };
    effects.iter().map(effect).collect()
}

/// The animation `name`, if the project has one that repeats.
fn repeating(project: &Project, name: Option<&str>) -> Option<AnimationSnapshot> {
    let name = name?;
    let keyframes = project.animations().get(name)?;
    keyframes.looped.then(|| AnimationSnapshot {
        name: name.to_owned(),
        keyframes: keyframes.clone(),
    })
}

/// The characters and the props.
fn sprites(
    project: &Project,
    stage: &StageState,
) -> (Vec<CharacterSnapshot>, Vec<CharacterSnapshot>) {
    let settings = &project.manifest.stage;
    let shown: Vec<&CharacterState> = stage
        .characters
        .iter()
        .filter(|character| !character.behind_cg)
        .collect();
    let focus = stage.focus.as_deref().filter(|focus| {
        settings.auto_speaker_focus && shown.iter().any(|character| character.id == *focus)
    });
    let positions = formation(&shown, settings.auto_formation);
    let props: Vec<&PropState> = stage.props.iter().filter(|prop| !prop.behind_cg).collect();

    // Drawing order: the script's `z`, then the characters before the props,
    // then the speaker, then who came last.
    let who = shown
        .iter()
        .map(|who| (who.z, false, focus == Some(who.id.as_str())));
    let things = props.iter().map(|prop| (prop.z, true, false));
    let depths: Vec<_> = who.chain(things).collect();
    let mut order: Vec<usize> = (0..depths.len()).collect();
    order.sort_by_key(|i| (depths[*i], *i));
    let mut ranks = vec![0; depths.len()];
    for (rank, i) in order.into_iter().enumerate() {
        ranks[i] = rank;
    }
    let prop_ranks = ranks.split_off(shown.len());

    let snapshot = |((character, (x, y)), z): ((&&CharacterState, (f64, f64)), usize)| {
        let CharacterState { id, expression, .. } = *character;
        let card = project.cast.get(id);
        let dress = Dress {
            outfit: stage.outfits.get(id).map(String::as_str),
            pose: character.pose.as_deref(),
        };
        let sprite = project.sprite(id, expression, dress).unwrap_or_default();
        let model = project.model(id, expression, dress);
        // A card without a list of them has nothing to tell apart.
        let dress = card.map(|card| card.dressed(dress)).unwrap_or_default();
        let told = |name: Option<&str>, known: fn(&Character) -> &Vec<String>| {
            let known = card.is_some_and(|card| !known(card).is_empty());
            name.filter(|_| known).map(str::to_owned)
        };
        let speaking = focus == Some(id);
        let emphasis = if speaking { SPEAKER_SCALE } else { 1.0 };
        let (anchor_x, anchor_y) = card.map_or((0.5, 1.0), |card| card.anchor);
        let LookState { opacity, tint, .. } = character.look;
        CharacterSnapshot {
            id: id.clone(),
            prop: false,
            name: card.map_or(id, |card| &card.name).clone(),
            color: card.map_or("#94a3b8", |card| &card.theme_color).to_owned(),
            expression: expression.clone(),
            outfit: told(dress.outfit, |card| &card.outfits),
            pose: told(dress.pose, |card| &card.poses),
            layers: sprite.layers,
            offsets: sprite.offsets,
            placeholder: sprite.description,
            facing: card.map(|card| card.facing).unwrap_or_default(),
            x,
            y,
            anchor_x,
            anchor_y,
            scale: character.scale * card.map_or(1.0, |card| card.default_scale) * emphasis,
            flip: character.flip,
            z,
            brightness: match focus {
                Some(_) if !speaking => settings.dim_non_speaker_brightness,
                _ => 1.0,
            },
            speaking,
            rotate: character.look.rotate,
            opacity,
            tint,
            blend: character.look.blend,
            effects: effects(&character.look.effects),
            animation: repeating(project, character.look.animation.as_deref()),
            frames: sprite.frames,
            mouth: sprite.mouth,
            blink: sprite.blink,
            model,
        }
    };
    let characters = shown.iter().zip(positions).zip(ranks).map(snapshot);
    let things = props.iter().zip(prop_ranks);
    let props = things.map(|(prop, z)| thing(project, prop, z));
    (characters.collect(), props.collect())
}

/// What a prop is called among the characters, whose ids have no `:`.
pub(crate) fn prop_id(key: &str) -> String {
    format!("prop:{key}")
}

fn thing(project: &Project, prop: &PropState, z: usize) -> CharacterSnapshot {
    let path = project.asset(AssetKind::Prop, &prop.key);
    let (x, y) = match prop.at {
        Placement::Slot(slot) => (slot.x(), PROP_Y),
        Placement::Point(x, y) => (x, y),
    };
    CharacterSnapshot {
        id: prop_id(&prop.key),
        prop: true,
        name: prop.key.clone(),
        color: "#94a3b8".to_owned(),
        expression: String::new(),
        outfit: None,
        pose: None,
        layers: path.map(str::to_owned).into_iter().collect(),
        offsets: Vec::new(),
        placeholder: prop.description.clone(),
        facing: Facing::default(),
        x,
        y,
        anchor_x: 0.5,
        anchor_y: 0.5,
        scale: prop.size / SPRITE_HEIGHT,
        flip: prop.flip,
        z,
        brightness: 1.0,
        speaking: false,
        rotate: prop.look.rotate,
        opacity: prop.look.opacity,
        tint: prop.look.tint,
        blend: prop.look.blend,
        effects: effects(&prop.look.effects),
        animation: repeating(project, prop.look.animation.as_deref()),
        frames: project.prop_frames(&prop.key),
        mouth: Vec::new(),
        blink: Vec::new(),
        model: None,
    }
}

/// Where each character stands. A character placed by the script takes the
/// nearest place of the formation; the others share the rest, from left to
/// right in the order they came on.
fn formation(characters: &[&CharacterState], automatic: bool) -> Vec<(f64, f64)> {
    let mut free = if automatic {
        slots(characters.len())
    } else {
        Vec::new()
    };
    let given: Vec<Option<(f64, f64)>> = characters
        .iter()
        .map(|character| {
            let at = match character.at? {
                Placement::Slot(slot) => (slot.x(), 1.0),
                Placement::Point(x, y) => (x, y),
            };
            let distance = |i: &usize| (free[*i] - at.0).abs();
            let nearest = (0..free.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)));
            if let Some(nearest) = nearest {
                free.remove(nearest);
            }
            Some(at)
        })
        .collect();
    let mut free = free.into_iter();
    given
        .into_iter()
        .map(|at| at.unwrap_or_else(|| (free.next().unwrap_or(0.5), 1.0)))
        .collect()
}

fn slots(count: usize) -> Vec<f64> {
    match count {
        0 => Vec::new(),
        1 => vec![0.5],
        2 => vec![0.3, 0.7],
        3 => vec![0.2, 0.5, 0.8],
        4 => vec![0.15, 0.38, 0.62, 0.85],
        _ => {
            let step = 0.8 / (count - 1) as f64;
            (0..count).map(|i| 0.1 + step * i as f64).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use kuroko_script::ast::Slot;

    use super::*;

    fn places(at: &[Option<Placement>]) -> Vec<f64> {
        let characters: Vec<CharacterState> = at
            .iter()
            .map(|at| CharacterState {
                id: String::new(),
                expression: String::new(),
                pose: None,
                at: *at,
                scale: 1.0,
                flip: false,
                z: 0,
                behind_cg: false,
                look: LookState::default(),
            })
            .collect();
        let characters: Vec<_> = characters.iter().collect();
        formation(&characters, true)
            .into_iter()
            .map(|(x, _)| x)
            .collect()
    }

    #[test]
    fn characters_spread_evenly() {
        assert_eq!(places(&[None]), [0.5]);
        assert_eq!(places(&[None; 2]), [0.3, 0.7]);
        assert_eq!(places(&[None; 3]), [0.2, 0.5, 0.8]);
        assert_eq!(places(&[None; 4]), [0.15, 0.38, 0.62, 0.85]);
        assert_eq!(places(&[None; 5]).len(), 5);
    }

    #[test]
    fn placed_characters_take_a_place_of_the_formation() {
        let left = Some(Placement::Slot(Slot::Left));
        assert_eq!(places(&[None, left]), [0.7, 0.25]);
        assert_eq!(
            places(&[None, Some(Placement::Point(0.9, 0.5)), None]),
            [0.2, 0.9, 0.5]
        );
    }
}
