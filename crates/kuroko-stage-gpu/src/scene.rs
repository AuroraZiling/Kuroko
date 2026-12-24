//! What is on stage at any moment, and how it gets there.
//!
//! Nothing here knows of a graphics card: a [`Scene`] takes the states the
//! story hands over, each with its cues, and says where everything is at a
//! time. `packages/kuroko-player-ui/src/stage` does the same with views where
//! there is no graphics card; the two show the same picture.

use kuroko_project::Tint;
use kuroko_vm::{Backdrop, CharacterSnapshot, StageCue, StageSnapshot};
use serde::Deserialize;

use crate::{
    play::{self, Look, Played, Pose, Repeated},
    strength::Effects,
    tween::{Ease, Motion, Tween},
};

/// How tall a sprite of scale 1 is, against the stage.
pub(crate) const SPRITE_HEIGHT: f64 = 0.9;
/// How far a sliding entrance comes from, against the stage's height.
const SLIDE: f64 = 160.0 / 1080.0;
/// How far the strongest shake moves the stage, against its height.
const SHAKE: f64 = 0.035;
/// One swing of a shake.
const SWING: f64 = 0.045;
/// What moves without a cue: a walk, a change of size, of light and of face,
/// the camera.
const GLIDE: f64 = 0.4;
const FOCUS: f64 = 0.18;
const FACE: f64 = 0.16;
const CAMERA: f64 = 0.6;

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

    /// Whether an animation plays once on `id`.
    fn animated<'a>(cues: &'a [StageCue], id: &str) -> Option<&'a kuroko_project::Keyframes> {
        cues.iter().find_map(|cue| match cue {
            StageCue::Animate { on, keyframes } if on == id => Some(keyframes),
            _ => None,
        })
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Passage {
    Dissolve,
    FadeBlack,
    FadeWhite,
    WipeLeft,
    Blinds,
    Rule,
    /// One the game brings itself, by name.
    Own(String),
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
            "dissolve" => Passage::Dissolve,
            own => Passage::Own(own.to_owned()),
        })
    }

    /// Its number in the shader; one of the game's own is not there.
    pub(crate) fn number(&self) -> u32 {
        match self {
            Passage::Dissolve | Passage::Own(_) => 0,
            Passage::FadeBlack => 1,
            Passage::FadeWhite => 2,
            Passage::WipeLeft => 3,
            Passage::Blinds => 4,
            Passage::Rule => 5,
        }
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
    rotate: Tween,
    /// How opaque they are while they stand there.
    clear: Tween,
    tint: [Tween; 3],
    /// Their entrance and their exit.
    opacity: Tween,
    slide_x: Tween,
    slide_y: Tween,
    pop: Tween,
    /// An animation that plays once, and one that repeats.
    played: Option<Played>,
    repeated: Repeated,
    /// Since when they have this face, and since when they had the last one:
    /// frames count from there.
    since: f64,
    since_before: f64,
    /// Whether they had this face at once, as when a story is read back in:
    /// what a model does as it begins is over then.
    at_once: bool,
    effects: Effects,
    leaving: bool,
}

impl Sprite {
    fn new(character: CharacterSnapshot, alive: f64) -> Self {
        let CharacterSnapshot {
            x,
            y,
            scale,
            brightness,
            rotate,
            opacity,
            tint,
            ..
        } = character;
        let mut repeated = Repeated::default();
        repeated.change(character.animation.as_ref(), alive, true);
        let mut effects = Effects::default();
        effects.change(&character.effects, &[], None, 0.0, How::AtOnce);
        Self {
            character,
            before: None,
            face: Tween::still(1.0),
            x: Tween::still(x),
            y: Tween::still(y),
            scale: Tween::still(scale),
            light: Tween::still(brightness),
            rotate: Tween::still(rotate),
            clear: Tween::still(opacity),
            tint: play::color(tint.unwrap_or(Tint::NONE)).map(Tween::still),
            opacity: Tween::still(1.0),
            slide_x: Tween::still(0.0),
            slide_y: Tween::still(0.0),
            pop: Tween::still(1.0),
            played: None,
            repeated,
            since: alive,
            since_before: alive,
            at_once: false,
            effects,
            leaving: false,
        }
    }

    /// Takes the place the snapshot gives them.
    fn place(
        &mut self,
        next: CharacterSnapshot,
        walk: Option<Motion>,
        cues: &[StageCue],
        clock: Clock,
        how: How,
    ) {
        let Clock { now, alive } = clock;
        if how == How::AtOnce {
            // Whatever they were doing is over, their entrance too. What they
            // do again and again goes on.
            let mut repeated = std::mem::take(&mut self.repeated);
            repeated.change(next.animation.as_ref(), alive, true);
            let (since, at_once) = match same_face(&self.character, &next) {
                true => (self.since, self.at_once),
                false => (alive, true),
            };
            *self = Self {
                repeated,
                since,
                at_once,
                ..Self::new(next, alive)
            };
            return;
        }
        self.repeated.change(next.animation.as_ref(), alive, false);
        let on = Some(next.id.as_str());
        self.effects.change(&next.effects, cues, on, now, how);
        let animated = StageState::animated(cues, &next.id);
        let walks = (next.x, next.y) != (self.x.target(), self.y.target());
        let motion = match (how, walk) {
            // They are at its end already, and it leads there.
            _ if animated.is_some() => AT_ONCE,
            (How::Moving, Some(walk)) => walk,
            (How::Moving, None) => Motion::Timing(if walks { GLIDE } else { FOCUS }, Ease::InOut),
            _ => AT_ONCE,
        };
        if let Some(keyframes) = animated.filter(|_| how == How::Moving) {
            self.played = Some(Played::new(keyframes.clone(), now));
        }
        let [red, green, blue] = play::color(next.tint.unwrap_or(Tint::NONE));
        let [r, g, b] = &mut self.tint;
        // What does not move may take its time where nothing else does.
        let fade = match (how, walk) {
            (How::Calm, Some(Motion::Timing(duration, _))) => Motion::Timing(duration, Ease::InOut),
            (How::Calm, _) => Motion::Timing(GLIDE, Ease::InOut),
            _ => motion,
        };
        for (value, to) in [
            (&mut self.clear, next.opacity),
            (r, red),
            (g, green),
            (b, blue),
        ] {
            if value.target() != to {
                value.go(to, now, fade);
            }
        }
        for (value, to) in [
            (&mut self.x, next.x),
            (&mut self.y, next.y),
            (&mut self.scale, next.scale),
            (&mut self.rotate, next.rotate),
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
                self.since_before = self.since;
            }
            self.face = Tween::new(0.0, 1.0, now, Motion::Timing(FACE, Ease::Out));
            self.since = alive;
            self.at_once = false;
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
            rotate,
            clear,
            tint,
            opacity,
            slide_x,
            slide_y,
            pop,
            played,
            effects,
            ..
        } = self;
        let mut values = [
            face, x, y, scale, light, rotate, clear, opacity, slide_x, slide_y, pop,
        ]
        .into_iter()
        .chain(tint);
        values.any(|value| value.moving(now))
            || played.as_ref().is_some_and(|played| played.moving(now))
            || effects.moving(now)
    }

    /// Them at one moment. Where `lively` is not, nothing moves by itself.
    fn shot(&self, clock: Clock, lively: bool, speech: &Speech) -> (SpriteShot<'_>, Option<f64>) {
        let Clock { now, alive } = clock;
        let character = &self.character;
        let pose = match lively {
            true => self.repeated.at(alive),
            false => Pose::REST,
        };
        let played = self.played.as_ref().filter(|played| played.moving(now));
        let played = played.map_or(Pose::REST, |played| played.at(now));
        // One that plays says how opaque they are and in which color.
        let clear = played.opacity.unwrap_or_else(|| self.clear.at(now));
        let tint = played.tint.unwrap_or_else(|| self.tint.map(|c| c.at(now)));
        let light = self.light.at(now);
        let over = pose.tint.unwrap_or([1.0; 3]);
        let (look, next) = match lively {
            true => self.look(alive, speech),
            false => {
                let frame = play::still_frame(character);
                let look = Look {
                    frame,
                    ..Look::default()
                };
                (look, None)
            }
        };
        let scale = self.scale.at(now) * self.pop.at(now) * played.scale * pose.scale;
        let opacity = self.opacity.at(now) * clear * pose.opacity.unwrap_or(1.0);
        let age = |since: f64| if lively { alive - since } else { 0.0 };
        let before = self.before.as_ref().map(|before| Face {
            character: before,
            look: match lively {
                true => Look {
                    frame: play::frame(before, self.since_before, alive).0,
                    ..Look::default()
                },
                false => Look::default(),
            },
            age: age(self.since_before),
        });
        let shot = SpriteShot {
            character,
            face: Face {
                character,
                look,
                age: age(self.since),
            },
            before,
            mix: self.face.at(now) as f32,
            x: (self.x.at(now) + played.x + pose.x) as f32,
            y: (self.y.at(now) + played.y + pose.y) as f32,
            slide: (self.slide_x.at(now) as f32, self.slide_y.at(now) as f32),
            scale: scale as f32,
            rotate: (self.rotate.at(now) + played.rotate + pose.rotate) as f32,
            opacity: opacity.clamp(0.0, 1.0) as f32,
            light: std::array::from_fn(|i| (tint[i] * over[i] * light) as f32),
            effects: self.effects.at(now),
            acting: Acting {
                since: self.since,
                settled: self.at_once || !lively,
                alive: lively.then_some(alive),
                mouth: match lively {
                    true => speech.level(&character.id, alive) as f32,
                    false => 0.0,
                },
            },
        };
        (shot, next)
    }

    /// Which of their pictures are to be seen, and until when.
    fn look(&self, alive: f64, speech: &Speech) -> (Look, Option<f64>) {
        let character = &self.character;
        let seed = play::seed(&character.id);
        let (frame, next_frame) = play::frame(character, self.since, alive);
        let (blink, next_blink) = play::blink(seed, character.blink.len(), alive);
        let steps = character.mouth.len();
        let (mouth, next_mouth) = match speech.mouths.get(&character.id) {
            Some(level) => (play::mouth(steps, *level), None),
            None if speech.talking.as_deref() == Some(&character.id) => {
                play::talking(seed, steps, alive)
            }
            None => (None, None),
        };
        let next = [next_frame, next_blink, next_mouth].into_iter().flatten();
        let look = Look {
            frame,
            mouth,
            blink,
        };
        (look, next.reduce(f64::min))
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
    let pictures = (&a.layers, &a.offsets, &a.frames) == (&b.layers, &b.offsets, &b.frames);
    let models = a.model == b.model;
    pictures && models && (!a.layers.is_empty() || a.model.is_some() || card(a) == card(b))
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
pub(crate) enum How {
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

/// Two clocks, in seconds: one that goes on, for what leads somewhere, and one
/// that stands still under a menu, for what moves by itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Clock {
    pub(crate) now: f64,
    pub(crate) alive: f64,
}

/// Who speaks.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct Speech {
    /// How far the mouths of those whose voices play are open, from 0 to 1.
    pub(crate) mouths: std::collections::HashMap<String, f64>,
    /// Whose line is being written without a voice.
    pub(crate) talking: Option<String>,
}

impl Speech {
    /// How far the mouth of a model is open.
    fn level(&self, id: &str, alive: f64) -> f64 {
        match self.mouths.get(id) {
            Some(level) => level.clamp(0.0, 1.0),
            None if self.talking.as_deref() == Some(id) => play::chatter(play::seed(id), alive),
            None => 0.0,
        }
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
    roll: Tween,
    jolt: Option<Jolt>,
    /// What the camera does once, and what it does again and again.
    played: Option<Played>,
    repeated: Repeated,
    effects: Effects,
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
            roll: Tween::still(0.0),
            jolt: None,
            played: None,
            repeated: Repeated::default(),
            effects: Effects::default(),
        }
    }
}

impl Scene {
    /// Goes to `state` from now on. With `calm` nothing slides or shakes.
    pub(crate) fn apply(&mut self, state: StageState, clock: Clock, calm: bool) {
        let now = clock.now;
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
            self.roll = Tween::still(snapshot.camera.roll);
        }
        self.change_backdrop(&snapshot, &cues, now, how);
        self.move_camera(&snapshot, &cues, clock, how);
        self.effects
            .change(&snapshot.effects, &cues, None, now, how);
        self.change_sprites(&snapshot, &cues, clock, how);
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

    fn move_camera(&mut self, next: &StageSnapshot, cues: &[StageCue], clock: Clock, how: How) {
        let Clock { now, alive } = clock;
        let repeats = next.camera_animation.as_ref();
        self.repeated.change(repeats, alive, how == How::AtOnce);
        let animated = StageState::animated(cues, "camera");
        if how != How::Moving {
            self.played = None;
        } else if let Some(keyframes) = animated {
            self.played = Some(Played::new(keyframes.clone(), now));
        }
        let duration = cues.iter().find_map(|cue| match cue {
            StageCue::Camera { duration_ms } => Some(seconds(*duration_ms)),
            _ => None,
        });
        let motion = match how {
            How::Moving if animated.is_none() => {
                Motion::Timing(duration.unwrap_or(CAMERA), Ease::InOut)
            }
            _ => AT_ONCE,
        };
        for (value, to) in [
            (&mut self.zoom, next.camera.zoom),
            (&mut self.pan_x, next.camera.x),
            (&mut self.pan_y, next.camera.y),
            (&mut self.roll, next.camera.roll),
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

    fn change_sprites(&mut self, next: &StageSnapshot, cues: &[StageCue], clock: Clock, how: How) {
        let Clock { now, alive } = clock;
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
                sprite.place(character.clone(), walk, cues, clock, how);
                self.sprites.push(sprite);
                continue;
            }
            let mut sprite = Sprite::new(character.clone(), alive);
            sprite.at_once = how == How::AtOnce;
            if how != How::AtOnce {
                let on = Some(character.id.as_str());
                let effects = &mut sprite.effects;
                effects.change(&character.effects, cues, on, now, how);
            }
            if how == How::Moving
                && let Some(keyframes) = StageState::animated(cues, &character.id)
            {
                sprite.played = Some(Played::new(keyframes.clone(), now));
            }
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
            sprite.played.take_if(|played| !played.moving(now));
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
        self.played.take_if(|played| !played.moving(now));
    }

    /// Whether the picture will be another one a moment later. What never ends
    /// does not count.
    pub(crate) fn moving(&self, now: f64) -> bool {
        let camera = [&self.zoom, &self.pan_x, &self.pan_y, &self.roll];
        self.change.is_some()
            || self.jolt.is_some()
            || self.sprites.iter().any(|s| s.leaving || s.moving(now))
            || camera.iter().any(|value| value.moving(now))
            || self.played.is_some()
            || self.effects.moving(now)
    }

    /// Whether an animation repeats on something.
    pub(crate) fn repeats(&self, alive: f64) -> bool {
        let sprites = self.sprites.iter().map(|sprite| &sprite.repeated);
        let mut all = sprites.chain([&self.repeated]);
        all.any(|repeated| repeated.moving(alive))
    }

    /// The picture at one moment, or `None` before the first state. Where
    /// `lively` is not, nothing moves by itself.
    pub(crate) fn shot(&mut self, clock: Clock, lively: bool, speech: &Speech) -> Option<Shot<'_>> {
        let Clock { now, alive } = clock;
        self.sweep(now);
        let snapshot = self.snapshot.as_ref()?;
        let mut until: Option<f64> = None;
        let mut sprites: Vec<_> = self
            .sprites
            .iter()
            .map(|sprite| {
                let (shot, next) = sprite.shot(clock, lively, speech);
                until = [until, next].into_iter().flatten().reduce(f64::min);
                shot
            })
            .collect();
        sprites.sort_by_key(|sprite| sprite.character.z);
        let change = self.change.as_ref();
        let pose = match lively {
            true => self.repeated.at(alive),
            false => Pose::REST,
        };
        let played = self.played.as_ref();
        let played = played.map_or(Pose::REST, |played| played.at(now));
        let sum = |tween: &Tween, played: f64, pose: f64| (tween.at(now) + played + pose) as f32;
        Some(Shot {
            snapshot,
            before: change.and_then(|change| change.from.as_ref()),
            passage: change.map(|change| Crossing {
                passage: &change.passage,
                mask: change.mask.as_deref(),
                progress: change.progress.at(now) as f32,
            }),
            sprites,
            zoom: (self.zoom.at(now) * played.scale * pose.scale) as f32,
            pan: (
                sum(&self.pan_x, played.x, pose.x),
                sum(&self.pan_y, played.y, pose.y),
            ),
            roll: sum(&self.roll, played.rotate, pose.rotate),
            shake: self.jolt.map_or((0.0, 0.0), |jolt| {
                let (x, y) = jolt.at(now);
                (x as f32, y as f32)
            }),
            effects: self.effects.at(now),
            until,
            age: if lively { alive } else { 0.0 },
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
    /// In degrees: how far the camera leans to the right.
    pub(crate) roll: f32,
    /// Against the stage's height.
    pub(crate) shake: (f32, f32),
    /// Those over the whole stage that are on, by name.
    pub(crate) effects: Vec<(&'a str, f32)>,
    /// When someone will look different, on the clock that stands still under
    /// a menu.
    pub(crate) until: Option<f64>,
    /// How long backdrops that move have been moving.
    pub(crate) age: f64,
}

/// How far a transition is.
#[derive(Debug)]
pub(crate) struct Crossing<'a> {
    pub(crate) passage: &'a Passage,
    pub(crate) mask: Option<&'a str>,
    pub(crate) progress: f32,
}

/// One face of a character.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Face<'a> {
    pub(crate) character: &'a CharacterSnapshot,
    pub(crate) look: Look,
    /// How long they have had it, in seconds.
    pub(crate) age: f64,
}

/// A character at one moment.
#[derive(Debug)]
pub(crate) struct SpriteShot<'a> {
    pub(crate) character: &'a CharacterSnapshot,
    pub(crate) face: Face<'a>,
    /// The face that goes.
    pub(crate) before: Option<Face<'a>>,
    /// How much of the new face is there.
    pub(crate) mix: f32,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// Against the stage's height.
    pub(crate) slide: (f32, f32),
    pub(crate) scale: f32,
    /// In degrees, clockwise.
    pub(crate) rotate: f32,
    pub(crate) opacity: f32,
    /// What each color is multiplied by.
    pub(crate) light: [f32; 3],
    /// The effects on them alone, by name.
    pub(crate) effects: Vec<(&'a str, f32)>,
    pub(crate) acting: Acting,
}

/// What a model has to know of the moment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Acting {
    /// Since when they have this face.
    pub(crate) since: f64,
    /// Whether they had it at once: what it begins with is over.
    pub(crate) settled: bool,
    /// The clock that stands still under a menu; none where nothing moves by
    /// itself.
    pub(crate) alive: Option<f64>,
    /// How far the mouth is open, from 0 to 1.
    pub(crate) mouth: f32,
}

pub(crate) fn seconds(ms: u32) -> f64 {
    f64::from(ms) / 1000.0
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::strength::amount;

    impl Scene {
        fn go(&mut self, state: StageState, now: f64, calm: bool) {
            self.apply(state, Clock { now, alive: now }, calm);
        }

        fn see(&mut self, now: f64) -> Shot<'_> {
            let clock = Clock { now, alive: now };
            let shot = self.shot(clock, true, &Speech::default());
            shot.expect("a picture")
        }
    }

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
        scene.go(state("hill", vec![], json!([]), true), 0.0, false);
        let cues = json!([
            { "cue": "backdrop", "transition": "rule", "mask": "clock.png", "duration_ms": 1000 }
        ]);
        scene.go(state("shore", vec![], cues, false), 1.0, false);
        let shot = scene.see(1.5);
        assert_eq!(shot.before.map(|b| b.key.as_str()), Some("hill"));
        let crossing = shot.passage.expect("on its way");
        assert_eq!(
            (crossing.passage, crossing.mask),
            (&Passage::Rule, Some("clock.png"))
        );
        assert!((crossing.progress - 0.5).abs() < 1e-6);
        assert!(scene.moving(1.5));
        assert!(scene.see(2.0).passage.is_none());
        assert!(!scene.moving(2.0));
    }

    #[test]
    fn people_come_change_and_go() {
        let mut scene = Scene::default();
        scene.go(state("hill", vec![], json!([]), true), 0.0, false);
        let enter = json!([
            { "cue": "enter", "character": "rin", "animation": "slide_left", "duration_ms": 400 }
        ]);
        let rin = |x, face| vec![character("rin", x, face)];
        scene.go(state("hill", rin(0.5, "normal"), enter, false), 0.0, false);
        let shot = scene.see(0.0);
        assert_eq!(shot.sprites[0].opacity, 0.0);
        assert!(shot.sprites[0].slide.0 < 0.0);
        assert_eq!(scene.see(0.5).sprites[0].opacity, 1.0);

        // Another face fades in, and a place without a cue is walked to.
        scene.go(state("hill", rin(0.3, "shy"), json!([]), false), 1.0, false);
        let shot = scene.see(1.08);
        assert!(shot.sprites[0].before.is_some() && shot.sprites[0].mix < 1.0);
        assert!((0.3..0.5).contains(&shot.sprites[0].x));

        let cast = character("rin", 0.3, "shy");
        let exit = json!([
            { "cue": "exit", "character": cast, "animation": "fade", "duration_ms": 200 }
        ]);
        scene.go(state("hill", vec![], exit, false), 2.0, false);
        assert_eq!(scene.see(2.1).sprites.len(), 1);
        assert_eq!(scene.see(2.3).sprites.len(), 0);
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
        scene.go(state("hill", rin.clone(), cues.clone(), false), 0.0, false);
        assert!(scene.moving(0.1));
        let shot = scene.see(0.1);
        assert!(shot.shake != (0.0, 0.0) && amount(&shot.effects, "flash") > 0.5);

        scene.go(state("shore", rin, cues, true), 0.2, false);
        assert!(!scene.moving(0.2));
        let shot = scene.see(0.2);
        assert_eq!(
            (shot.shake, amount(&shot.effects, "flash")),
            ((0.0, 0.0), 0.0)
        );
        assert_eq!((shot.sprites[0].opacity, shot.sprites[0].scale), (1.0, 1.0));
    }

    #[test]
    fn less_motion_fades_and_does_not_move() {
        let mut scene = Scene::default();
        scene.go(state("hill", vec![], json!([]), true), 0.0, true);
        let cues = json!([
            { "cue": "backdrop", "transition": "blinds", "duration_ms": 1000 },
            { "cue": "shake", "intensity": 1.0, "duration_ms": 900 },
            { "cue": "enter", "character": "rin", "animation": "slide_up", "duration_ms": 900 }
        ]);
        let rin = vec![character("rin", 0.5, "normal")];
        scene.go(state("shore", rin, cues, false), 0.0, true);
        let shot = scene.see(0.3);
        assert_eq!(shot.shake, (0.0, 0.0));
        assert_eq!(shot.sprites[0].slide, (0.0, 0.0));
        assert!((0.0..1.0).contains(&shot.sprites[0].opacity));
        assert_eq!(shot.passage.map(|c| c.passage), Some(&Passage::Dissolve));
    }

    #[test]
    fn an_animation_leads_to_where_it_ends() {
        let mut scene = Scene::default();
        let rin = |x| vec![character("rin", x, "normal")];
        scene.go(state("hill", rin(0.2), json!([]), true), 0.0, false);
        // The story has moved them already: the way there is what is left.
        let keyframes = json!({
            "duration_ms": 1000,
            "x": [{ "at": 0, "value": -0.3, "ease": "linear" }, { "at": 1000, "value": 0.0, "ease": "linear" }],
            "opacity": [{ "at": 0, "value": 0.5, "ease": "linear" }, { "at": 1000, "value": 1.0, "ease": "linear" }]
        });
        let cues = json!([{ "cue": "animate", "on": "rin", "keyframes": keyframes }]);
        scene.go(state("hill", rin(0.5), cues.clone(), false), 1.0, false);
        let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-4, "{a} is not {b}");
        near(scene.see(1.0).sprites[0].x, 0.2);
        near(scene.see(1.5).sprites[0].x, 0.35);
        near(scene.see(1.5).sprites[0].opacity, 0.75);
        assert!(scene.moving(1.5));
        near(scene.see(2.0).sprites[0].x, 0.5);
        assert!(!scene.moving(2.0));
        // Less motion shows the end at once.
        scene.go(state("hill", rin(0.8), cues, false), 3.0, true);
        near(scene.see(3.0).sprites[0].x, 0.8);
    }

    #[test]
    fn what_repeats_goes_on_and_rests_in_a_still() {
        let mut scene = Scene::default();
        let mut rin = character("rin", 0.5, "normal");
        let keyframes = json!({
            "duration_ms": 1000, "loop": true,
            "rotate": [{ "at": 0, "value": 0.0, "ease": "linear" }, { "at": 1000, "value": 40.0, "ease": "linear" }]
        });
        rin["animation"] = json!({ "name": "spin", "keyframes": keyframes });
        rin["mouth"] = json!(["half.png", "open.png"]);
        rin["blink"] = json!(["closed.png"]);
        scene.go(
            state("hill", vec![rin.clone()], json!([]), true),
            0.0,
            false,
        );
        assert_eq!(scene.see(2.25).sprites[0].rotate, 10.0);
        // An instant change does not begin it anew.
        scene.go(state("shore", vec![rin], json!([]), true), 2.25, false);
        assert_eq!(scene.see(2.5).sprites[0].rotate, 20.0);
        assert!(scene.repeats(9.0) && !scene.moving(9.0));
        let clock = Clock {
            now: 2.5,
            alive: 2.5,
        };
        let speech = Speech {
            mouths: [("rin".to_owned(), 0.9)].into(),
            talking: None,
        };
        let shot = scene.shot(clock, true, &speech).expect("a picture");
        assert_eq!(shot.sprites[0].face.look.mouth, Some(1));
        assert!(shot.until.is_some_and(|until| until > 2.5));
        let still = scene.shot(clock, false, &speech).expect("a picture");
        assert_eq!((still.sprites[0].rotate, still.until), (0.0, None));
        assert_eq!(still.sprites[0].face.look, Look::default());
    }

    #[test]
    fn an_effect_is_on_one_alone() {
        let mut scene = Scene::default();
        let two = || {
            vec![
                character("rin", 0.3, "normal"),
                character("sora", 0.7, "calm"),
            ]
        };
        scene.go(state("hill", two(), json!([]), true), 0.0, false);
        let cues = json!([
            { "cue": "burst", "name": "glitch", "on": "rin", "intensity": 1.0, "duration_ms": 1000 }
        ]);
        scene.go(state("hill", two(), cues, false), 1.0, false);
        let shot = scene.see(1.12);
        assert!(shot.effects.is_empty() && shot.sprites[1].effects.is_empty());
        assert!(amount(&shot.sprites[0].effects, "glitch") > 0.9);
        assert!(scene.moving(1.5) && !scene.moving(2.1));
    }
}
