//! `kuroko playtest`.

use std::path::Path;
use std::sync::Arc;

use kuroko_vm::{PlaytestRunner, RouteReport, Story, SweepReport};
use serde::Serialize;

use crate::output::{self, Outcome, Output};
use kuroko_tools::Finding;
use kuroko_tools::Game;

/// A game that cannot be played as it is.
#[derive(Serialize)]
struct Unplayable {
    ok: bool,
    diagnostics: Vec<Finding>,
}

#[derive(Serialize)]
struct Route {
    ok: bool,
    route: Vec<usize>,
    #[serde(flatten)]
    report: RouteReport,
}

#[derive(Serialize)]
struct Sweep {
    ok: bool,
    endings_reached: usize,
    endings_total: usize,
    #[serde(flatten)]
    report: SweepReport,
}

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    route: Option<Vec<usize>>,
) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    if !game.report.is_playable() {
        let report = Unplayable {
            ok: false,
            diagnostics: game.errors(),
        };
        output.result(&report, |report| output::findings(&report.diagnostics))?;
        return Ok(Outcome::Problems);
    }
    let runner = PlaytestRunner::new(Arc::new(Story::new(game.loaded.project)));
    let ok = match route {
        Some(route) => {
            let report = runner.route(&route);
            let ok = report.finished && report.diagnostics.is_empty();
            output.result(&Route { ok, route, report }, |route| {
                describe_route(&route.report)
            })?;
            ok
        }
        None => {
            let report = runner.sweep();
            let sweep = Sweep {
                ok: report.passed(),
                endings_reached: report
                    .endings
                    .iter()
                    .filter(|ending| ending.reached)
                    .count(),
                endings_total: report.endings.len(),
                report,
            };
            output.result(&sweep, describe_sweep)?;
            sweep.ok
        }
    };
    Ok(Outcome::of(ok))
}

fn describe_route(report: &RouteReport) -> String {
    let mut text = String::new();
    for step in &report.steps {
        let label = &step.label;
        let speaker = step
            .speaker
            .as_deref()
            .map(|name| format!("{name}: "))
            .unwrap_or_default();
        let place = format!("{}#{}:{}", label.scene, label.label, step.line);
        text.push_str(&format!("{place}  {speaker}{}\n", step.text));
        for (index, option) in &step.options {
            let mark = if step.chosen == Some(*index) {
                ">"
            } else {
                " "
            };
            text.push_str(&format!("  {mark} {index} {option}\n"));
        }
    }
    problems(&mut text, &report.notices, &report.diagnostics);
    match (&report.ending, &report.stopped) {
        (Some(ending), _) => {
            let title = ending.title.as_deref().unwrap_or("untitled");
            text.push_str(&format!("Ending {}: {title}", ending.id));
        }
        (None, Some(reason)) => text.push_str(&format!("Stopped: {reason}")),
        (None, None) => text.push_str("The story ends without an ending"),
    }
    text
}

fn describe_sweep(sweep: &Sweep) -> String {
    let report = &sweep.report;
    let mut text = String::new();
    for ending in &report.endings {
        let title = ending.ending.title.as_deref().unwrap_or("untitled");
        let how = match (&ending.route, ending.playthrough) {
            (Some(route), playthrough) => {
                let route: Vec<_> = route.iter().map(ToString::to_string).collect();
                let again = match playthrough {
                    Some(n) if n > 1 => format!(" in playthrough {n}"),
                    _ => String::new(),
                };
                format!("reached by --route {}{again}", route.join(","))
            }
            (None, _) => "not reached".to_owned(),
        };
        text.push_str(&format!("{} \"{title}\": {how}\n", ending.ending.id));
    }
    for label in &report.unreached {
        text.push_str(&format!(
            "{}#{}: some of it is never shown\n",
            label.scene, label.label
        ));
    }
    for end in &report.silent_ends {
        text.push_str(&format!("{end}: the story stops without an ending\n"));
    }
    problems(&mut text, &report.notices, &report.diagnostics);
    if !report.complete {
        text.push_str("The story is too large to try everything\n");
    }
    text.push_str(&format!(
        "{} of {} endings, {} of {} beats",
        sweep.endings_reached, sweep.endings_total, report.beats_reached, report.beats
    ));
    text
}

fn problems(text: &mut String, notices: &[String], diagnostics: &[kuroko_script::Diagnostic]) {
    for notice in notices {
        text.push_str(&format!("notice: {notice}\n"));
    }
    if !diagnostics.is_empty() {
        let found: Vec<_> = diagnostics.iter().map(Finding::from).collect();
        text.push_str(&output::findings(&found));
        text.push('\n');
    }
}
