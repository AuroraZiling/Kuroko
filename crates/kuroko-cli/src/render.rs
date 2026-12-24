//! `kuroko render`.

use std::{fs, path::Path, sync::Arc};

use anyhow::{Context as _, anyhow};
use image::ImageFormat;
use kuroko_project::Project;
use kuroko_stage_gpu::{Offscreen, StageExtras};
use kuroko_tools::{Game, live::Place};
use kuroko_vm::{PersistentStore, Story, Vm};
use serde::Serialize;

use crate::output::{Outcome, Output};

/// A picture that was taken.
#[derive(Debug, Serialize)]
struct Report {
    ok: bool,
    out: String,
    width: u32,
    height: u32,
    scene: String,
    label: String,
    /// Where the beat is in the scene's file.
    line: u32,
    beat: Option<String>,
    speaker: Option<String>,
    text: String,
    /// Whether a player can get there; else the stage is a guess.
    exact: bool,
    notices: Vec<String>,
}

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    scene: String,
    beat: Option<String>,
    out: &Path,
    width: Option<u32>,
) -> anyhow::Result<Outcome> {
    let png = out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"));
    anyhow::ensure!(png, "a picture is a PNG file: `{}` is not", out.display());
    let game = Game::open(dir)?;
    let project = game.project();
    let place = place(project, scene, beat);
    let (scene, offset) = place.find(project).map_err(anyhow::Error::msg)?;
    let anchor = scene
        .anchor_at(offset)
        .ok_or_else(|| anyhow!("there is no beat at this place of `{}`", scene.id))?;
    let beats = scene.label_beats(&anchor.label);
    let beat = beats.and_then(|beats| beats.beats.get(anchor.ordinal));
    let beat = beat.context("the beat is not in the scene")?;

    let story = Arc::new(Story::new(project.clone()));
    let mut vm = Vm::new(story, PersistentStore::default());
    let there = vm.jump_to_anchor(&anchor)?;
    vm.finish_beat();
    let snapshot = vm.snapshot();
    let width = width.unwrap_or(snapshot.width);
    let extras = StageExtras::of(project);
    let picture = Offscreen::open()?.still(snapshot, dir, extras, width)?;
    if let Some(folder) = out.parent() {
        fs::create_dir_all(folder)
            .with_context(|| format!("cannot make the folder `{}`", folder.display()))?;
    }
    picture
        .save_with_format(out, ImageFormat::Png)
        .with_context(|| format!("cannot write `{}`", out.display()))?;

    let report = Report {
        ok: true,
        out: out.display().to_string().replace('\\', "/"),
        width: picture.width(),
        height: picture.height(),
        scene: scene.id.clone(),
        label: anchor.label,
        line: scene.line_col(beat.span.start).0,
        beat: beat.id.clone(),
        speaker: beat.speaker.clone(),
        text: beat.text.clone(),
        exact: there.exact,
        notices: there.transition.notices,
    };
    output.result(&report, describe)?;
    Ok(Outcome::Clean)
}

/// A beat is named by its frozen id, by a label, or by a line.
fn place(project: &Project, scene: String, beat: Option<String>) -> Place {
    let mut place = Place {
        scene,
        ..Place::default()
    };
    let label = beat.as_ref().filter(|beat| {
        let scene = project.scene(&place.scene);
        scene.is_some_and(|scene| scene.label(beat).is_some())
    });
    if label.is_some() {
        place.label = beat;
    } else if let Some(line) = beat.as_ref().and_then(|beat| beat.parse().ok()) {
        place.line = Some(line);
    } else {
        place.beat = beat;
    }
    place
}

fn describe(report: &Report) -> String {
    let Report {
        out,
        width,
        height,
        scene,
        label,
        line,
        text,
        ..
    } = report;
    let speaker = report.speaker.as_deref();
    let speaker = speaker.map(|name| format!("{name}: ")).unwrap_or_default();
    let mut lines =
        format!("{out}: {width} × {height}, {scene}#{label}, line {line}\n  {speaker}{text}\n");
    if !report.exact {
        lines.push_str("  No way through the story leads here; the stage is a guess.\n");
    }
    for notice in &report.notices {
        lines.push_str(&format!("  {notice}\n"));
    }
    lines
}
