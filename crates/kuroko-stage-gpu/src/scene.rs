//! What is on stage at any moment, and how it gets there.
//!
//! Nothing here knows of a graphics card: a [`Scene`] takes the states the
//! story hands over, each with its cues, and says where everything is at a
//! time. `packages/kuroko-player-ui/src/stage` does the same with views where
//! there is no graphics card; the two show the same picture.

use std::collections::BTreeMap;

use kuroko_vm::{Backdrop, CharacterSnapshot, StageCue, StageSnapshot};
use serde::Deserialize;

use crate::tween::{Ease, Motion, Tween};

/// How tall a sprite of scale 1 is, against the stage.
pub(crate) const SPRITE_HEIGHT: f64 = 0.9;
/// How far a sliding entrance comes from, against the stage's height.
const SLIDE: f64 = 160.0 / 1080.0;
/// How far the strongest shake moves the stage, against its height.
const SHAKE: f64 = 0.035;
/// One swing of a shake.
const SWING: f64 = 0.045;
/// What moves without a cue: a walk, a change of size, of light and of face,
/// the camera, an effect.
const GLIDE: f64 = 0.4;
const FOCUS: f64 = 0.18;
const FACE: f64 = 0.16;
const CAMERA: f64 = 0.6;
const EFFECT: f64 = 0.4;

/// The screen effects, in the order the shaders take them.
pub(crate) const EFFECTS: [&str; 9] = [
    "sepia", "blur", "vignette", "flash", "glitch", "rain", "snow", "sakura", "dust",
];
pub(crate) const SEPIA: usize = 0;
pub(crate) const BLUR: usize = 1;
pub(crate) const VIGNETTE: usize = 2;
pub(crate) const FLASH: usize = 3;
pub(crate) const GLITCH: usize = 4;
pub(crate) const RAIN: usize = 5;

/// What the stage shows, and how it gets there.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct StageState {
    /// The stage once everything is in its place.
    pub snapshot: StageSnapshot,
    /// How the changes are animated.
    #[serde(default)]
    pub cues: Vec<StageCue>,
    /// Everything takes its place at once.
    #[serde(default)]
    pub instant: bool,
}

impl StageState {
    /// The stage as `snapshot` says, with nothing moving.
    pub fn settled(snapshot: StageSnapshot) -> Self {
        Self {
            snapshot,
            cues: Vec::new(),
            instant: true,
        }
    }

    /// The mask its transition follows.
    pub(crate) fn mask(&self) -> Option<&str> {
        self.cues.iter().find_map(|cue| match cue {
            StageCue::Backdrop { mask, .. } if !self.instant => mask.as_deref(),
            _ => None,
        })
    }
}

/// A transition between two backdrops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub(crate) enum Passage {
    Dissolve = 0,
    FadeBlack = 1,
    FadeWhite = 2,
    WipeLeft = 3,
    Blinds = 4,
    Rule = 5,
}

impl Passage {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "none" => return None,
            "fade_black" => Passage::FadeBlack,
            "fade_white" => Passage::FadeWhite,
            "wipe_left" => Passage::WipeLeft,
            "blinds" => Passage::Blinds,
            "rule" => Passage::Rule,
            _ => Passage::Dissolve,
        })
    }
}

#[derive(Debug, Clone)]
struct Change {
    from: Option<Backdrop>,
    passage: Passage,
    mask: Option<String>,
    progress: Tween,
}

/// One character, from their entrance to the end of their exit.
#[derive(Debug, Clone)]
struct Sprite {
    character: CharacterSnapshot,
    /// The face that goes, while the new one comes.
    before: Option<CharacterSnapshot>,
    face: Tween,
    x: Tween,
    y: Tween,
    scale: Tween,
    light: Tween,
    opacity: Tween,
    slide_x: Tween,
    slide_y: Tween,
    pop: Tween,
    leaving: bool,
}

impl Sprite {
    fn new(character: CharacterSnapshot) -> Self {
        let CharacterSnapshot {
            x,
            y,
            scale,
            brightness,
            ..
        } = character;
        Self {
            character,
            before: None,
            face: Tween::still(1.0),
            x: Tween::still(x),
            y: Tween::still(y),
            scale: Tween::still(scale),
            light: Tween::still(brightness),
            opacity: Tween::still(1.0),
            slide_x: Tween::still(0.0),
            slide_y: Tween::still(0.0),
            pop: Tween::still(1.0),
            leaving: false,
        }
    }

    /// Takes the place the snapshot gives them.
    fn place(&mut self, next: CharacterSnapshot, walk: Option<Motion>, now: f64, how: How) {
        if how == How::AtOnce {
            // Whatever they were doing is over, their entrance too.
            *self = Self::new(next);
            return;
        }
        let walks = (next.x, next.y) != (self.x.target(), self.y.target());
        let motion = match (how, walk) {
            (How::Moving, Some(walk)) => walk,
            (How::Moving, None) => Motion::Timing(if walks { GLIDE } else { FOCUS }, Ease::InOut),
            _ => AT_ONCE,
        };
        for (value, to) in [
            (&mut self.x, next.x),
            (&mut self.y, next.y),
            (&mut self.scale, next.scale),
        ] {
            if value.target() != to || motion == AT_ONCE {
                value.go(to, now, motion);
            }
        }
        if self.light.target() != next.brightness {
            let light = Motion::Timing(FOCUS, Ease::Settle);
            self.light.go(next.brightness, now, light);
        }
        if !same_face(&self.character, &next) {
            // A face that is hardly there yet gives way to the next.
            let known = self.face.at(now) >= 0.5 || self.before.is_none();
            let last = std::mem::replace(&mut self.character, next);
            if known {
                self.before = Some(last);
            }
            self.face = Tween::new(0.0, 1.0, now, Motion::Timing(FACE, Ease::Out));
        } else {
            self.character = next;
        }
    }

    fn enter(&mut self, animation: &str, duration: f64, now: f64, how: How) {
        if animation == "none" {
            return;
        }
        let motion = Motion::Timing(duration, Ease::Out);
        self.opacity = Tween::new(0.0, 1.0, now, motion);
        if how == How::Calm {
            return;
        }
        let (x, y) = slide(animation);
        self.slide_x = Tween::new(x, 0.0, now, motion);
        self.slide_y = Tween::new(-y, 0.0, now, motion);
        if animation == "pop" {
            let spring = Motion::Spring {
                stiffness: 320.0,
                damping: 18.0,
            };
            self.pop = Tween::new(0.92, 1.0, now, spring);
        }
    }

    fn exit(&mut self, animation: &str, duration: f64, now: f64, how: How) {
        self.leaving = true;
        let motion = match animation {
            "none" => AT_ONCE,
            _ => Motion::Timing(duration, Ease::In),
        };
        self.opacity.go(0.0, now, motion);
        if how == How::Calm {
            return;
        }
        let (x, y) = slide(animation);
        self.slide_x.go(x, now, motion);
        self.slide_y.go(y, now, motion);
        if animation == "pop" {
            self.pop.go(0.92, now, motion);
        }
    }

    fn moving(&self, now: f64) -> bool {
        let Self {
            face,
            x,
            y,
            scale,
            light,
            opacity,
            slide_x,
            slide_y,
            pop,
            ..
        } = self;
        [face, x, y, scale, light, opacity, slide_x, slide_y, pop]
            .iter()
            .any(|value| value.moving(now))
    }
}

/// Whether two states of a character are drawn from the same pictures.
fn same_face(a: &CharacterSnapshot, b: &CharacterSnapshot) -> bool {
    let card = |c: &CharacterSnapshot| {
        (
            c.name.clone(),
            c.color.clone(),
            c.look(),
            c.placeholder.clone(),
        )
    };
    a.layers == b.layers && (!a.layers.is_empty() || card(a) == card(b))
}

/// Left and right name the side they come from or go to, up and down the way
/// they move.
fn slide(animation: &str) -> (f64, f64) {
    match animation {
        "slide_left" => (-SLIDE, 0.0),
        "slide_right" => (SLIDE, 0.0),
        "slide_up" => (0.0, -SLIDE),
        "slide_down" => (0.0, SLIDE),
        _ => (0.0, 0.0),
    }
}

const AT_ONCE: Motion = Motion::Timing(0.0, Ease::Linear);

/// How changes are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum How {
    Moving,
    /// The player asked for less motion: things fade, and nothing moves.
    Calm,
    AtOnce,
}

/// A shake that comes to rest.
#[derive(Debug, Clone, Copy)]
struct Jolt {
    start: f64,
    duration: f64,
    intensity: f64,
}

impl Jolt {
    /// Where the stage is thrown, alternating and never twice the same.
    fn at(&self, now: f64) -> (f64, f64) {
        let swings = (self.duration / SWING).round().max(4.0);
        let along = |phase: f64| {
            let throw = |i: f64| {
                if i <= 0.0 || i >= swings {
                    return 0.0;
                }
                let left = 1.0 - i / swings;
                (i * 2.4 + phase).sin() * self.intensity * SHAKE * left * left
            };
            let at = ((now - self.start) / self.duration * swings).clamp(0.0, swings);
            let (i, rest) = (at.floor(), at.fract());
            throw(i) * (1.0 - rest) + throw(i + 1.0) * rest
        };
        (along(0.0), along(1.9) * 0.6)
    }
}

/// How strong an effect is.
#[derive(Debug, Clone, Copy)]
struct Strength {
    lasting: Tween,
    /// One that comes at once and goes slowly: its start, length and peak.
    burst: Option<(f64, f64, f64)>,
}

impl Strength {
    fn none() -> Self {
        Self {
            lasting: Tween::still(0.0),
            burst: None,
        }
    }

    fn at(&self, now: f64) -> f64 {
        /// How much of a burst's time it takes to come.
        const RISE: f64 = 0.12;
        let burst = self.burst.map_or(0.0, |(start, duration, peak)| {
            let time = (now - start) / duration;
            match time {
                t if t >= 1.0 => 0.0,
                t if t < RISE => peak * Ease::Out.at(t / RISE),
                t => peak * (1.0 - (t - RISE) / (1.0 - RISE)),
            }
        });
        self.lasting.at(now).max(burst)
    }

    fn moving(&self, now: f64) -> bool {
        let bursting = |(start, duration, _): (f64, f64, f64)| now < start + duration;
        self.lasting.moving(now) || self.burst.is_some_and(bursting)
    }
}

/// Everything on stage, in motion.
#[derive(Debug)]
pub(crate) struct Scene {
    snapshot: Option<StageSnapshot>,
    change: Option<Change>,
    sprites: Vec<Sprite>,
    zoom: Tween,
    pan_x: Tween,
    pan_y: Tween,
    jolt: Option<Jolt>,
    effects: [Strength; EFFECTS.len()],
    /// Those the game brings itself, by name.
    own_effects: BTreeMap<String, Strength>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            snapshot: None,
            change: None,
            sprites: Vec::new(),
            zoom: Tween::still(1.0),
            pan_x: Tween::still(0.0),
            pan_y: Tween::still(0.0),
            jolt: None,
            effects: [Strength::none(); EFFECTS.len()],
            own_effects: BTreeMap::new(),
        }
    }
}

impl Scene {
    /// Goes to `state` from `now` on. With `calm` nothing slides or shakes.
    pub(crate) fn apply(&mut self, state: StageState, now: f64, calm: bool) {
        let StageState {
            snapshot,
            cues,
            instant,
        } = state;
        let how = match (instant, calm) {
            (true, _) => How::AtOnce,
            (false, true) => How::Calm,
            (false, false) => How::Moving,
        };
        if self.snapshot.is_none() {
            // There is no camera yet that could move.
            self.zoom = Tween::still(snapshot.camera.zoom);
            self.pan_x = Tween::still(snapshot.camera.x);
            self.pan_y = Tween::still(snapshot.camera.y);
        }
        self.change_backdrop(&snapshot, &cues, now, how);
        self.move_camera(&snapshot, &cues, now, how);
        self.change_effects(&snapshot, &cues, now, how);
        self.change_sprites(&snapshot, &cues, now, how);
        self.snapshot = Some(snapshot);
    }

    fn change_backdrop(&mut self, next: &StageSnapshot, cues: &[StageCue], now: f64, how: How) {
        let before = self.snapshot.as_ref().and_then(|s| s.backdrop.clone());
        if before == next.backdrop {
            if how == How::AtOnce {
                self.change = None;
            }
            return;
        }
        let cue = cues.iter().find_map(|cue| match cue {
            StageCue::Backdrop {
                transition,
                mask,
                duration_ms,
            } => Some((Passage::named(transition)?, mask.clone(), *duration_ms)),
            _ => None,
        });
        self.change = cue.filter(|_| how != How::AtOnce).map(|cue| {
            let (passage, mask, duration_ms) = cue;
            let motion = Motion::Timing(seconds(duration_ms), Ease::Linear);
            Change {
                from: before,
                passage: match how {
                    How::Calm => Passage::Dissolve,
                    _ => passage,
                },
                mask,
                progress: Tween::new(0.0, 1.0, now, motion),
            }
        });
    }

    fn move_camera(&mut self, next: &StageSnapshot, cues: &[StageCue], now: f64, how: How) {
        let duration = cues.iter().find_map(|cue| match cue {
            StageCue::Camera { duration_ms } => Some(seconds(*duration_ms)),
            _ => None,
        });
        let motion = match how {
            How::Moving => Motion::Timing(duration.unwrap_or(CAMERA), Ease::InOut),
            _ => AT_ONCE,
        };
        for (value, to) in [
            (&mut self.zoom, next.camera.zoom),
            (&mut self.pan_x, next.camera.x),
            (&mut self.pan_y, next.camera.y),
        ] {
            if value.target() != to || motion == AT_ONCE {
                value.go(to, now, motion);
            }
        }
        let jolt = cues.iter().find_map(|cue| match cue {
            StageCue::Shake {
                intensity,
                duration_ms,
            } => Some(Jolt {
                start: now,
                duration: seconds(*duration_ms).max(0.001),
                intensity: *intensity,
            }),
            _ => None,
        });
        if how != How::Moving {
            self.jolt = None;
        } else if jolt.is_some() {
            self.jolt = jolt;
        }
    }

    fn change_effects(&mut self, next: &StageSnapshot, cues: &[StageCue], now: f64, how: How) {
        let wanted: BTreeMap<&str, f64> = next
            .effects
            .iter()
            .map(|effect| (effect.name.as_str(), effect.intensity))
            .collect();
        // One that is gone needs no place any more.
        self.own_effects
            .retain(|_, effect| effect.moving(now) || effect.lasting.target() > 0.0);
        for name in wanted.keys() {
            if !EFFECTS.contains(name) && !self.own_effects.contains_key(*name) {
                self.own_effects
                    .insert((*name).to_owned(), Strength::none());
            }
        }
        let own = self.own_effects.iter_mut();
        let own = own.map(|(name, strength)| (name.as_str(), strength));
        for (name, strength) in EFFECTS.into_iter().zip(&mut self.effects).chain(own) {
            let to = wanted.get(name).copied().unwrap_or_default();
            if how == How::AtOnce {
                strength.lasting = Tween::still(to);
                strength.burst = None;
                continue;
            }
            for cue in cues {
                match cue {
                    StageCue::Burst {
                        name: burst,
                        intensity,
                        duration_ms,
                    } if burst == name => {
                        let peak = match (how, name) {
                            (How::Calm, "flash") => intensity / 3.0,
                            (How::Calm, _) => 0.0,
                            _ => *intensity,
                        };
                        let duration = seconds(*duration_ms).max(0.001);
                        strength.burst = Some((now, duration, peak));
                    }
                    _ => {}
                }
            }
            if strength.lasting.target() != to {
                let duration = cues.iter().find_map(|cue| match cue {
                    StageCue::Effect {
                        name: changed,
                        duration_ms,
                    } if changed == name => Some(seconds(*duration_ms)),
                    _ => None,
                });
                let duration = duration.unwrap_or(EFFECT);
                let motion = Motion::Timing(duration, Ease::InOut);
                strength.lasting.go(to, now, motion);
            }
        }
    }

    fn change_sprites(&mut self, next: &StageSnapshot, cues: &[StageCue], now: f64, how: How) {
        self.sweep(now);
        let mut before = std::mem::take(&mut self.sprites);
        if how == How::AtOnce {
            before.retain(|sprite| !sprite.leaving);
        }
        for character in next.sprites() {
            let known = before
                .iter()
                .position(|sprite| !sprite.leaving && sprite.character.id == character.id);
            if let Some(known) = known {
                let walk = cues.iter().find_map(|cue| match cue {
                    StageCue::Move {
                        character: who,
                        duration_ms,
                        ease,
                    } if *who == character.id => Some(match ease.as_str() {
                        "spring" => Motion::Spring {
                            stiffness: 180.0,
                            damping: 18.0,
                        },
                        ease => Motion::Timing(seconds(*duration_ms), Ease::named(ease)),
                    }),
                    _ => None,
                });
                let mut sprite = before.remove(known);
                sprite.place(character.clone(), walk, now, how);
                self.sprites.push(sprite);
                continue;
            }
            let mut sprite = Sprite::new(character.clone());
            let entrance = cues.iter().find_map(|cue| match cue {
                StageCue::Enter {
                    character: who,
                    animation,
                    duration_ms,
                } if *who == character.id => Some((animation, seconds(*duration_ms))),
                _ => None,
            });
            if let Some((animation, duration)) = entrance
                && how != How::AtOnce
            {
                sprite.enter(animation, duration, now, how);
            }
            self.sprites.push(sprite);
        }
        for mut sprite in before {
            if !sprite.leaving {
                let exit = cues.iter().find_map(|cue| match cue {
                    StageCue::Exit {
                        character: who,
                        animation,
                        duration_ms,
                    } if who.id == sprite.character.id => Some((animation, seconds(*duration_ms))),
                    _ => None,
                });
                let Some((animation, duration)) = exit.filter(|_| how != How::AtOnce) else {
                    continue;
                };
                sprite.exit(animation, duration, now, how);
            }
            self.sprites.push(sprite);
        }
    }

    /// Lets go of what is over.
    fn sweep(&mut self, now: f64) {
        self.sprites
            .retain(|sprite| !sprite.leaving || sprite.opacity.moving(now));
        for sprite in &mut self.sprites {
            if !sprite.face.moving(now) {
                sprite.before = None;
            }
        }
        if self
            .change
            .as_ref()
            .is_some_and(|c| !c.progress.moving(now))
        {
            self.change = None;
        }
        if self
            .jolt
            .is_some_and(|jolt| now >= jolt.start + jolt.duration)
        {
            self.jolt = None;
        }
    }

    /// Whether the picture will be another one a moment later. Weather does
    /// not count: it never ends.
    pub(crate) fn moving(&self, now: f64) -> bool {
        let camera = [&self.zoom, &self.pan_x, &self.pan_y];
        self.change.is_some()
            || self.jolt.is_some()
            || self.sprites.iter().any(|s| s.leaving || s.moving(now))
            || camera.iter().any(|value| value.moving(now))
            || self
                .effects
                .iter()
                .chain(self.own_effects.values())
                .any(|effect| effect.moving(now))
    }

    /// The picture at `now`, or `None` before the first state.
    pub(crate) fn shot(&mut self, now: f64) -> Option<Shot<'_>> {
        self.sweep(now);
        let snapshot = self.snapshot.as_ref()?;
        let mut sprites: Vec<_> = self
            .sprites
            .iter()
            .map(|sprite| SpriteShot {
                character: &sprite.character,
                before: sprite.before.as_ref(),
                mix: sprite.face.at(now) as f32,
                x: sprite.x.at(now) as f32,
                y: sprite.y.at(now) as f32,
                slide: (sprite.slide_x.at(now) as f32, sprite.slide_y.at(now) as f32),
                scale: (sprite.scale.at(now) * sprite.pop.at(now)) as f32,
                opacity: sprite.opacity.at(now) as f32,
                light: sprite.light.at(now) as f32,
            })
            .collect();
        sprites.sort_by_key(|sprite| sprite.character.z);
        let change = self.change.as_ref();
        Some(Shot {
            snapshot,
            before: change.and_then(|change| change.from.as_ref()),
            passage: change.map(|change| Crossing {
                passage: change.passage,
                mask: change.mask.as_deref(),
                progress: change.progress.at(now) as f32,
            }),
            sprites,
            zoom: self.zoom.at(now) as f32,
            pan: (self.pan_x.at(now) as f32, self.pan_y.at(now) as f32),
            shake: self.jolt.map_or((0.0, 0.0), |jolt| {
                let (x, y) = jolt.at(now);
                (x as f32, y as f32)
            }),
            effects: self.effects.map(|effect| effect.at(now) as f32),
            own_effects: self
                .own_effects
                .iter()
                .map(|(name, effect)| (name.as_str(), effect.at(now) as f32))
                .filter(|(_, amount)| *amount > 0.0)
                .collect(),
        })
    }
}

/// The stage at one moment.
#[derive(Debug)]
pub(crate) struct Shot<'a> {
    pub(crate) snapshot: &'a StageSnapshot,
    /// The backdrop a transition leaves.
    pub(crate) before: Option<&'a Backdrop>,
    pub(crate) passage: Option<Crossing<'a>>,
    /// From the back to the front.
    pub(crate) sprites: Vec<SpriteShot<'a>>,
    pub(crate) zoom: f32,
    pub(crate) pan: (f32, f32),
    /// Against the stage's height.
    pub(crate) shake: (f32, f32),
    pub(crate) effects: [f32; EFFECTS.len()],
    /// The effects the game brings itself that are on, by name.
    pub(crate) own_effects: Vec<(&'a str, f32)>,
}

impl Shot<'_> {
    /// Whether something in it moves by itself.
    pub(crate) fn lives(&self) -> bool {
        self.effects[GLITCH..].iter().any(|amount| *amount > 0.0)
    }
}

/// How far a transition is.
#[derive(Debug)]
pub(crate) struct Crossing<'a> {
    pub(crate) passage: Passage,
    pub(crate) mask: Option<&'a str>,
    pub(crate) progress: f32,
}

/// A character at one moment.
#[derive(Debug)]
pub(crate) struct SpriteShot<'a> {
    pub(crate) character: &'a CharacterSnapshot,
    /// The face that goes.
    pub(crate) before: Option<&'a CharacterSnapshot>,
    /// How much of the new face is there.
    pub(crate) mix: f32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// Against the stage's height.
    pub(crate) slide: (f32, f32),
    pub(crate) scale: f32,
    pub(crate) opacity: f32,
    pub(crate) light: f32,
}

fn seconds(ms: u32) -> f64 {
    f64::from(ms) / 1000.0
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn character(id: &str, x: f64, expression: &str) -> Value {
        json!({
            "id": id, "name": id, "color": "#f472b6", "expression": expression, "layers": [],
            "placeholder": null, "facing": "right", "x": x, "y": 1.0, "anchor_x": 0.5,
            "anchor_y": 1.0, "scale": 1.0, "flip": false, "z": 0, "brightness": 1.0,
            "speaking": false
        })
    }

    fn state(backdrop: &str, characters: Vec<Value>, cues: Value, instant: bool) -> StageState {
        let state = json!({
            "snapshot": {
                "width": 1920, "height": 1080, "fit_mode": "letterbox", "video": null,
                "backdrop": { "kind": "bg", "key": backdrop, "description": null, "path": null },
                "characters": characters, "camera": { "zoom": 1.0, "x": 0.0, "y": 0.0 },
                "effects": []
            },
            "cues": cues,
            "instant": instant,
        });
        serde_json::from_value(state).expect("the JSON the interface sends")
    }

    #[test]
    fn a_transition_leaves_one_backdrop_for_another() {
        let mut scene = Scene::default();
        scene.apply(state("hill", vec![], json!([]), true), 0.0, false);
        let cues = json!([
            { "cue": "backdrop", "transition": "rule", "mask": "clock.png", "duration_ms": 1000 }
        ]);
        scene.apply(state("shore", vec![], cues, false), 1.0, false);
        let shot = scene.shot(1.5).expect("a picture");
        assert_eq!(shot.before.map(|b| b.key.as_str()), Some("hill"));
        let crossing = shot.passage.expect("on its way");
        assert_eq!(
            (crossing.passage, crossing.mask),
            (Passage::Rule, Some("clock.png"))
        );
        assert!((crossing.progress - 0.5).abs() < 1e-6);
        assert!(scene.moving(1.5));
        assert!(scene.shot(2.0).expect("a picture").passage.is_none());
        assert!(!scene.moving(2.0));
    }

    #[test]
    fn people_come_change_and_go() {
        let mut scene = Scene::default();
        scene.apply(state("hill", vec![], json!([]), true), 0.0, false);
        let enter = json!([
            { "cue": "enter", "character": "rin", "animation": "slide_left", "duration_ms": 400 }
        ]);
        let rin = |x, face| vec![character("rin", x, face)];
        scene.apply(state("hill", rin(0.5, "normal"), enter, false), 0.0, false);
        let shot = scene.shot(0.0).expect("a picture");
        assert_eq!(shot.sprites[0].opacity, 0.0);
        assert!(shot.sprites[0].slide.0 < 0.0);
        assert_eq!(scene.shot(0.5).expect("a picture").sprites[0].opacity, 1.0);

        // Another face fades in, and a place without a cue is walked to.
        scene.apply(state("hill", rin(0.3, "shy"), json!([]), false), 1.0, false);
        let shot = scene.shot(1.08).expect("a picture");
        assert!(shot.sprites[0].before.is_some() && shot.sprites[0].mix < 1.0);
        assert!((0.3..0.5).contains(&shot.sprites[0].x));

        let cast = character("rin", 0.3, "shy");
        let exit = json!([
            { "cue": "exit", "character": cast, "animation": "fade", "duration_ms": 200 }
        ]);
        scene.apply(state("hill", vec![], exit, false), 2.0, false);
        assert_eq!(scene.shot(2.1).expect("a picture").sprites.len(), 1);
        assert_eq!(scene.shot(2.3).expect("a picture").sprites.len(), 0);
    }

    #[test]
    fn at_once_leaves_nothing_moving() {
        let mut scene = Scene::default();
        let cues = json!([
            { "cue": "shake", "intensity": 1.0, "duration_ms": 900 },
            { "cue": "burst", "name": "flash", "intensity": 1.0, "duration_ms": 900 },
            { "cue": "enter", "character": "rin", "animation": "pop", "duration_ms": 900 }
        ]);
        let rin = vec![character("rin", 0.5, "normal")];
        scene.apply(state("hill", rin.clone(), cues.clone(), false), 0.0, false);
        assert!(scene.moving(0.1));
        let shot = scene.shot(0.1).expect("a picture");
        assert!(shot.shake != (0.0, 0.0) && shot.effects[FLASH] > 0.5);

        scene.apply(state("shore", rin, cues, true), 0.2, false);
        assert!(!scene.moving(0.2));
        let shot = scene.shot(0.2).expect("a picture");
        assert_eq!((shot.shake, shot.effects[FLASH]), ((0.0, 0.0), 0.0));
        assert_eq!((shot.sprites[0].opacity, shot.sprites[0].scale), (1.0, 1.0));
    }

    #[test]
    fn less_motion_fades_and_does_not_move() {
        let mut scene = Scene::default();
        scene.apply(state("hill", vec![], json!([]), true), 0.0, true);
        let cues = json!([
            { "cue": "backdrop", "transition": "blinds", "duration_ms": 1000 },
            { "cue": "shake", "intensity": 1.0, "duration_ms": 900 },
            { "cue": "enter", "character": "rin", "animation": "slide_up", "duration_ms": 900 }
        ]);
        let rin = vec![character("rin", 0.5, "normal")];
        scene.apply(state("shore", rin, cues, false), 0.0, true);
        let shot = scene.shot(0.3).expect("a picture");
        assert_eq!(shot.shake, (0.0, 0.0));
        assert_eq!(shot.sprites[0].slide, (0.0, 0.0));
        assert!((0.0..1.0).contains(&shot.sprites[0].opacity));
        assert_eq!(shot.passage.map(|c| c.passage), Some(Passage::Dissolve));
    }
}
