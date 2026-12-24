//! Pictures of a stage, taken without a window. They need something that
//! draws: a graphics card, or the system's software renderer.
#![allow(missing_docs)]

mod models;
mod motion;
mod pictures;
mod stills;
mod weather;

use std::{fs, path::Path, sync::OnceLock, time::Duration};

use image::{Rgba, RgbaImage};
use kuroko_stage_gpu::{Offscreen, StageState, StageView};
use serde_json::{Value, json};
use tempfile::TempDir;

pub(crate) const RED: [u8; 4] = [220, 30, 30, 255];
pub(crate) const GREEN: [u8; 4] = [30, 200, 60, 255];
pub(crate) const BLUE: [u8; 4] = [30, 60, 220, 255];
pub(crate) const GRAY: [u8; 4] = [120, 120, 120, 255];
pub(crate) const CLEAR: [u8; 4] = [0, 0, 0, 0];

/// One for all tests: opening a graphics card takes longer than drawing.
pub(crate) fn camera() -> &'static Offscreen {
    static CAMERA: OnceLock<Offscreen> = OnceLock::new();
    CAMERA.get_or_init(|| Offscreen::open().expect("something that draws"))
}

/// A stage and the folder of its pictures.
pub(crate) struct Set {
    folder: TempDir,
    pub(crate) stage: StageView,
    pub(crate) size: (u32, u32),
}

impl Set {
    pub(crate) fn new() -> Self {
        let folder = tempfile::tempdir().expect("a folder");
        let stage = StageView::new().with_root(folder.path());
        Self {
            folder,
            stage,
            size: (640, 360),
        }
    }

    pub(crate) fn root(&self) -> &Path {
        self.folder.path()
    }

    /// A picture of the game: what `color` says at each place, from 0 to 1.
    pub(crate) fn picture(
        &self,
        name: &str,
        (width, height): (u32, u32),
        color: impl Fn(f32, f32) -> [u8; 4],
    ) {
        let path = self.root().join(name);
        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        let part = |i: u32, all: u32| (i as f32 + 0.5) / all as f32;
        RgbaImage::from_fn(width, height, |x, y| {
            Rgba(color(part(x, width), part(y, height)))
        })
        .save(path)
        .expect("a picture");
    }

    pub(crate) fn plain(&self, name: &str, color: [u8; 4]) {
        self.picture(name, (64, 36), |_, _| color);
    }

    pub(crate) fn show(&mut self, state: Value) {
        let state: StageState = serde_json::from_value(state).expect("a state");
        self.stage.show(state);
    }

    pub(crate) fn take(&mut self, seconds: f64) -> RgbaImage {
        let time = Duration::from_secs_f64(seconds);
        let taken = camera().take(&mut self.stage, self.size, time);
        taken.expect("a picture")
    }
}

/// A state with one backdrop, given by its file.
pub(crate) fn state(backdrop: Option<&str>, characters: Vec<Value>, cues: Value) -> Value {
    json!({
        "snapshot": {
            "width": 1920, "height": 1080, "fit_mode": "letterbox", "video": null,
            "backdrop": { "kind": "bg", "key": "place", "description": null, "path": backdrop },
            "characters": characters,
            "camera": { "zoom": 1.0, "x": 0.0, "y": 0.0 },
            "effects": []
        },
        "cues": cues
    })
}

/// Someone in the middle of the stage, made of `layers`.
pub(crate) fn someone(layers: &[&str]) -> Value {
    json!({
        "id": "rin", "name": "Rin", "color": "#f472b6", "expression": "normal",
        "layers": layers, "placeholder": null, "facing": "right",
        "x": 0.5, "y": 1.0, "anchor_x": 0.5, "anchor_y": 1.0, "scale": 1.0,
        "flip": false, "z": 0, "brightness": 1.0, "speaking": false
    })
}

/// The color at a place of the picture, from 0 to 1.
pub(crate) fn at(picture: &RgbaImage, x: f32, y: f32) -> [u8; 4] {
    let part = |at: f32, all: u32| ((at * all as f32) as u32).min(all - 1);
    picture
        .get_pixel(part(x, picture.width()), part(y, picture.height()))
        .0
}

/// `a` and `b` in equal parts.
pub(crate) fn halfway(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    std::array::from_fn(|i| ((u16::from(a[i]) + u16::from(b[i])) / 2) as u8)
}

#[track_caller]
pub(crate) fn assert_color(seen: [u8; 4], wanted: [u8; 4], within: u8) {
    let close = seen
        .iter()
        .zip(wanted)
        .all(|(seen, wanted)| seen.abs_diff(wanted) <= within);
    assert!(close, "{seen:?} is not {wanted:?}");
}
