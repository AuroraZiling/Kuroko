//! `kuroko playtest`.

use std::path::Path;

use kuroko_tools::{
    Finding, Game,
    report::{Playtest, Sweep},
};
use kuroko_vm::RouteReport;

use crate::output::{self, Outcome, Output};

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    route: Option<Vec<usize>>,
) -> anyhow::Result<Outcome> {
    let report = Playtest::run(Game::open(dir)?, route);
    output.result(&report, |report| match report {
        Playtest::Unplayable { diagnostics, .. } => output::findings(diagnostics),
        Playtest::Route(route) => describe_route(&route.report),
        Playtest::Sweep(sweep) => describe_sweep(sweep),
    })?;
    Ok(Outcome::of(report.ok()))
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
    let unreached = match report.complete {
        true => "some of it is never shown",
        false => "some of it was not reached",
    };
    for label in &report.unreached {
        text.push_str(&format!("{}#{}: {unreached}\n", label.scene, label.label));
    }
    for end in &report.silent_ends {
        text.push_str(&format!("{end}: the story stops without an ending\n"));
    }
    problems(&mut text, &report.notices, &report.diagnostics);
    if !report.complete {
        text.push_str("The story is too large to try everything: what was not reached may still be reachable\n");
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
