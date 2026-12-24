//! The stage as a GPU view of NSH.

use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::Duration,
};

use kuroko_model::Readers;
use kuroko_project::Particles;

use nsh_core::{JsonValue, Rgba};
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, wgpu};
use serde::Deserialize;

use crate::{
    alarm::Alarm,
    models::readers,
    painter::{Moment, Painter, StageExtras},
    scene::{Clock, Scene, Speech, StageState},
};

/// How long a change waits for its pictures before it is shown without them.
const PATIENCE: f64 = 1.5;

/// Draws the stage in a view's box. Its props:
///
/// - `stage`: `{ turn, state }`, a [`StageState`] and a number of the
///   interface's. The files in it are `file:` URLs, or paths in the folder of
///   [`with_root`](Self::with_root). Without a state the stage is empty again.
/// - `ahead`: the files the story needs next, nearest first.
/// - `paused`: what moves by itself stands still, as under a menu.
/// - `calm`: the player asked for less motion.
/// - `background`: what cards of backgrounds are headed with.
/// - `effects`, `transitions`: the programs of the game's own ones, by name.
/// - `particles`: what falls and floats, by name: [`Particles`] whose pictures
///   are files as those of `stage` are.
/// - `speech`: `{ mouths, talking }`: how far the mouths of those are open
///   whose voices play, from 0 to 1 by the character's id, and whose line is
///   being written without a voice.
///
/// Under a background video with a file the stage has no backdrop: the
/// interface plays it beneath the view.
///
/// Where nothing is, the view's own background shows. The event
/// `drawn { turn }` says which state is on the screen, once its pictures are,
/// and `loaded { files, shapes }` which of the files ahead are there or never
/// will be, with the width over the height of those that are models.
#[derive(Default)]
pub struct StageView {
    scene: Scene,
    painter: Option<Painter>,
    root: Option<PathBuf>,
    models: Readers,
    /// The states still to be shown, and since when the first one waits.
    states: VecDeque<Turn>,
    waits_since: Option<f64>,
    /// The turn shown and not yet told.
    untold: Option<i64>,
    /// The files ahead whose arrival is not told yet.
    ahead: Vec<String>,
    paused: bool,
    calm: bool,
    ground: Option<Rgba>,
    background: Option<String>,
    extras: StageExtras,
    speech: Speech,
    /// Nothing moves by itself: it is a picture, not a view.
    still: bool,
    /// How long it was not paused, when that was counted, and whether it stood
    /// still then.
    alive: Duration,
    counted: Duration,
    stood: bool,
    moving: bool,
    alarm: Option<Alarm>,
}

#[derive(Debug, Deserialize)]
struct Turn {
    turn: i64,
    state: Option<StageState>,
}

impl StageView {
    /// A stage with nothing on it.
    pub fn new() -> Self {
        Self {
            models: readers(),
            ..Self::default()
        }
    }

    /// Reads files without an address of their own in `root`.
    pub fn with_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.root = Some(root.into());
        self
    }

    /// Fills what nothing covers with `ground`.
    pub fn with_ground(mut self, ground: Rgba) -> Self {
        self.ground = Some(ground);
        self
    }

    /// Draws what the game brings to its stage itself.
    pub fn with_extras(mut self, extras: StageExtras) -> Self {
        self.extras = extras;
        self
    }

    /// Shows everyone as they are at rest: loops at their beginning, mouths
    /// closed and eyes open. What falls and floats is where it would be.
    pub fn at_rest(mut self) -> Self {
        self.still = true;
        self
    }

    /// Shows the characters that are models which one of `models` opens. The
    /// others are drawn from their pictures. Without this, it has the
    /// [`readers`] of this program.
    pub fn with_models(mut self, models: Readers) -> Self {
        self.models = models;
        self
    }

    /// Goes to `state` once its pictures are there.
    pub fn show(&mut self, state: StageState) {
        let state = Some(state);
        self.states.push_back(Turn { turn: 0, state });
    }

    /// Waits for the pictures of every state that is not shown yet, at most
    /// `patience` for each, for a picture without a clock. Call it after
    /// [`prepare`](GpuRenderer::prepare).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn develop(
        &mut self,
        view: (u32, u32),
        format: wgpu::TextureFormat,
        patience: Duration,
    ) {
        let Some(painter) = &mut self.painter else {
            return;
        };
        painter.begin(view, format);
        for state in self.states.iter().filter_map(|turn| turn.state.as_ref()) {
            painter.ready(state);
        }
        painter.wait(patience);
    }

    /// Gets ready to draw, if it is not.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn prepare_once(&mut self, cx: &GpuContext<'_>) {
        if self.painter.is_none() {
            self.prepare(cx);
        }
    }

    /// Shows the states whose turn it is.
    fn advance(&mut self, now: f64) {
        let Some(painter) = &mut self.painter else {
            return;
        };
        while let Some(next) = self.states.front() {
            let since = *self.waits_since.get_or_insert(now);
            let there = next.state.as_ref().is_none_or(|state| painter.ready(state));
            // Whoever is in a hurry does not wait for what is over already.
            if !there && self.states.len() == 1 && now - since < PATIENCE {
                break;
            }
            self.waits_since = None;
            if let Some(Turn { state, turn }) = self.states.pop_front() {
                match state {
                    Some(state) => {
                        let alive = self.alive.as_secs_f64();
                        self.scene.apply(state, Clock { now, alive }, self.calm);
                    }
                    None => self.scene = Scene::default(),
                }
                self.untold = Some(turn);
            }
        }
    }

    fn dress(&mut self) {
        let Some(painter) = &mut self.painter else {
            return;
        };
        if let Some(word) = &self.background {
            painter.background.clone_from(word);
        }
        if let Some(Rgba { r, g, b, .. }) = self.ground {
            painter.ground = wgpu::Color {
                r: r.into(),
                g: g.into(),
                b: b.into(),
                a: 1.0,
            };
        }
    }
}

/// The prop as `T`; what is wrong with it goes to the log.
fn read<T: serde::de::DeserializeOwned>(name: &str, value: Option<&JsonValue>) -> Option<T> {
    let value = value.filter(|value| !value.is_null())?;
    match serde_json::from_value(value.clone()) {
        Ok(value) => Some(value),
        Err(error) => {
            log::error!("the stage cannot read `{name}`: {error}");
            None
        }
    }
}

/// Those that can be read; one that cannot leaves the others alone.
fn read_particles(value: Option<&JsonValue>) -> BTreeMap<String, Particles> {
    let all: BTreeMap<String, JsonValue> = read("particles", value).unwrap_or_default();
    let all = all.into_iter();
    all.filter_map(|(name, value)| Some((name.clone(), read(&name, Some(&value))?)))
        .collect()
}

impl GpuRenderer for StageView {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        let (device, queue) = (cx.device().clone(), cx.queue().clone());
        let (root, models) = (self.root.clone(), self.models.clone());
        let mut painter = Painter::new(device, queue, root, cx.waker(), models);
        painter.set_extras(&self.extras);
        painter.fetch(&self.ahead);
        self.painter = Some(painter);
        self.alarm = Some(Alarm::new(cx.waker()));
        self.dress();
    }

    fn set_prop(&mut self, name: &str, value: Option<&JsonValue>) {
        let flag = || value.and_then(JsonValue::as_bool).unwrap_or(false);
        match name {
            "stage" => {
                if let Some(turn) = read::<Turn>(name, value) {
                    self.states.push_back(turn);
                }
            }
            "ahead" => {
                self.ahead = read(name, value).unwrap_or_default();
                if let Some(painter) = &mut self.painter {
                    painter.fetch(&self.ahead);
                }
            }
            "paused" => self.paused = flag(),
            "calm" => self.calm = flag(),
            "background" => {
                self.background = read(name, value);
                self.dress();
            }
            "effects" | "transitions" | "particles" => {
                let extras = &mut self.extras;
                match name {
                    "effects" => extras.effects = read(name, value).unwrap_or_default(),
                    "transitions" => extras.transitions = read(name, value).unwrap_or_default(),
                    _ => extras.particles = read_particles(value),
                }
                if let Some(painter) = &mut self.painter {
                    painter.set_extras(&self.extras);
                }
            }
            "speech" => self.speech = read(name, value).unwrap_or_default(),
            _ => log::warn!("the stage has no prop `{name}`"),
        }
    }

    fn animating(&self) -> bool {
        self.moving
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        let passed = frame.time().saturating_sub(self.counted);
        let stands = self.paused || self.calm;
        // The first picture may come late, as a browser takes its time.
        self.stood |= stands && self.counted.is_zero();
        self.counted = frame.time();
        if !self.stood {
            self.alive += passed;
        }
        self.stood = stands;
        let now = frame.time().as_secs_f64();
        let (view, format) = ((frame.width(), frame.height()), frame.format());
        let scale = frame.scale();
        let target = frame.target().clone();
        let Some(painter) = &mut self.painter else {
            return;
        };
        painter.begin(view, format);
        let there = |file: &String| painter.settled(file);
        let (loaded, ahead) = std::mem::take(&mut self.ahead).into_iter().partition(there);
        let loaded: Vec<String> = loaded;
        let shapes = loaded.iter();
        let shapes = shapes.filter_map(|file| Some((file.clone(), painter.shape(file)?)));
        let shapes: std::collections::BTreeMap<_, _> = shapes.collect();
        self.ahead = ahead;
        self.advance(now);

        let Some(painter) = &mut self.painter else {
            return;
        };
        self.moving = !self.states.is_empty();
        let alive = self.alive.as_secs_f64();
        let clock = Clock { now, alive };
        let lively = !self.still && !self.calm;
        let (moving, repeats) = (self.scene.moving(now), self.scene.repeats(alive));
        if let Some(shot) = self.scene.shot(clock, lively, &self.speech) {
            let moment = Moment {
                time: self.alive,
                scale,
            };
            painter.draw(frame.encoder(), (&target, format), &shot, moment);
            let lives = repeats || painter.lives(&shot) || painter.acting();
            self.moving |= moving || (lives && !self.stood);
            let until = painter.until().filter(|_| !self.moving && !self.stood);
            if let (Some(until), Some(alarm)) = (until, &self.alarm) {
                alarm.set(Duration::from_secs_f64((until - alive).max(0.0)));
            }
        } else {
            painter.clear(frame.encoder(), (&target, format));
        }
        if !loaded.is_empty() {
            let told = serde_json::json!({ "files": loaded, "shapes": shapes });
            frame.emit("loaded", told);
        }
        if let Some(turn) = self.untold.take() {
            frame.emit("drawn", serde_json::json!({ "turn": turn }));
        }
    }
}
