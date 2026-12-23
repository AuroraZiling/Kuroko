//! The stage as a GPU view of NSH.

use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::Duration,
};

use nsh_core::{JsonValue, Rgba};
use nsh_gpu::{GpuContext, GpuFrame, GpuRenderer, wgpu};
use serde::Deserialize;

use crate::{
    actor::DynamicActorFactory,
    painter::Painter,
    scene::{Scene, StageState},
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
/// - `effects`: the programs of the game's own effects, by name.
///
/// Where nothing is, the view's own background shows. The event
/// `drawn { turn }` says which state is on the screen, once its pictures are,
/// and `loaded { files }` which of the files ahead are there or never will be.
#[derive(Default)]
pub struct StageView {
    scene: Scene,
    painter: Option<Painter>,
    root: Option<PathBuf>,
    factory: Option<Box<dyn DynamicActorFactory>>,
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
    effects: BTreeMap<String, String>,
    /// How long it was not paused, and when that was counted.
    alive: Duration,
    counted: Duration,
    moving: bool,
}

#[derive(Debug, Deserialize)]
struct Turn {
    turn: i64,
    state: Option<StageState>,
}

impl StageView {
    /// A stage with nothing on it.
    pub fn new() -> Self {
        Self::default()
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

    /// Draws the effects that Kuroko does not have with these programs, by
    /// name: [`Project::effect_programs`](kuroko_project::Project::effect_programs).
    pub fn with_effects(mut self, programs: BTreeMap<String, String>) -> Self {
        self.effects = programs;
        self
    }

    /// Asks `factory` for a renderer of each character before their pictures
    /// are used.
    pub fn with_actors(mut self, factory: impl DynamicActorFactory) -> Self {
        self.factory = Some(Box::new(factory));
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
                    Some(state) => self.scene.apply(state, now, self.calm),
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

impl GpuRenderer for StageView {
    fn prepare(&mut self, cx: &GpuContext<'_>) {
        let (device, queue) = (cx.device().clone(), cx.queue().clone());
        let mut painter = Painter::new(device, queue, self.root.clone(), cx.waker());
        if let Some(factory) = self.factory.take() {
            painter.set_factory(factory);
        }
        painter.set_effects(&self.effects);
        painter.fetch(&self.ahead);
        self.painter = Some(painter);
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
            "effects" => {
                self.effects = read(name, value).unwrap_or_default();
                if let Some(painter) = &mut self.painter {
                    painter.set_effects(&self.effects);
                }
            }
            _ => log::warn!("the stage has no prop `{name}`"),
        }
    }

    fn animating(&self) -> bool {
        self.moving
    }

    fn render(&mut self, frame: &mut GpuFrame<'_>) {
        let passed = frame.time().saturating_sub(self.counted);
        self.counted = frame.time();
        if !self.paused && !self.calm {
            self.alive += passed;
        }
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
        self.ahead = ahead;
        self.advance(now);

        let Some(painter) = &mut self.painter else {
            return;
        };
        self.moving = !self.states.is_empty();
        if let Some(shot) = self.scene.shot(now) {
            painter.draw(frame.encoder(), (&target, format), &shot, self.alive, scale);
            let lives = shot.lives() || painter.lives(&shot) || painter.acting();
            self.moving |= self.scene.moving(now) || (lives && !self.paused && !self.calm);
        } else {
            painter.clear(frame.encoder(), (&target, format));
        }
        let loaded: Vec<String> = loaded;
        if !loaded.is_empty() {
            frame.emit("loaded", serde_json::json!({ "files": loaded }));
        }
        if let Some(turn) = self.untold.take() {
            frame.emit("drawn", serde_json::json!({ "turn": turn }));
        }
    }
}
