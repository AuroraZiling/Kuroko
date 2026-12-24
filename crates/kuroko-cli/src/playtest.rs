//! `kuroko playtest`.

use std::path::Path;

use anyhow::Context as _;
use kuroko_tools::{
    Finding, Game,
    report::{Playtest, Playthrough, Sweep},
};
use kuroko_vm::RouteReport;
use serde_json::Value;

use crate::output::{self, Outcome, Output};

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    route: Option<Vec<usize>>,
    returns: Option<&str>,
    rolls: Vec<i64>,
    set: Vec<(String, String)>,
) -> anyhow::Result<Outcome> {
    let returns: Vec<Value> = serde_json::from_str(returns.unwrap_or("[]"))
        .context("`--returns` takes a JSON list, such as `[true, 3]`")?;
    let set = set.into_iter();
    let how = Playthrough {
        route,
        returns,
        rolls,
        set: set.map(|(name, value)| (name, value.into())).collect(),
    };
    let report = Playtest::run(Game::open(dir)?, how)?;
    output.result(&report, |report| match report {
        Playtest::Unplayable { diagnostics, .. } => output::findings(diagnostics),
        Playtest::Route(route) => describe_route(&route.report),
        Playtest::Sweep(sweep) => describe_sweep(sweep),
    })?;
    Ok(Outcome::of(report.ok()))
}

/// Reads `name=value`.
pub(crate) fn assignment(text: &str) -> Result<(String, String), String> {
    let (name, value) = text
        .split_once('=')
        .ok_or("it takes `name=value`, such as `affection.rin=5`")?;
    Ok((name.trim().to_owned(), value.to_owned()))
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
        let returned = step.returned.as_ref();
        let returned = returned.map(|value| format!(" -> {value}"));
        let returned = returned.unwrap_or_default();
        text.push_str(&format!("{place}  {speaker}{}{returned}\n", step.text));
        for (index, option) in &step.options {
            let mark = if step.chosen == Some(*index) {
                ">"
            } else {
                " "
            };
            text.push_str(&format!("  {mark} {index} {option}\n"));
        }
    }
    if !report.rolls.is_empty() {
        text.push_str(&format!("Rolled {}\n", list(&report.rolls)));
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

fn list<T: ToString>(numbers: &[T]) -> String {
    let numbers: Vec<_> = numbers.iter().map(T::to_string).collect();
    numbers.join(",")
}

fn describe_sweep(sweep: &Sweep) -> String {
    let report = &sweep.report;
    let mut text = String::new();
    for ending in &report.endings {
        let title = ending.ending.title.as_deref().unwrap_or("untitled");
        let how = match (&ending.route, ending.playthrough) {
            (Some(route), playthrough) => {
                let again = match playthrough {
                    Some(n) if n > 1 => format!(" in playthrough {n}"),
                    _ => String::new(),
                };
                let returns = match serde_json::to_string(&ending.returns) {
                    Ok(returns) if !ending.returns.is_empty() => format!(" --returns '{returns}'"),
                    _ => String::new(),
                };
                let options = match route.is_empty() {
                    true => String::new(),
                    false => format!(" {}", list(route)),
                };
                let rolls = match ending.rolls.is_empty() {
                    true => String::new(),
                    false => format!(" --rolls {}", list(&ending.rolls)),
                };
                format!("reached by --route{options}{returns}{rolls}{again}")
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
    for replay in &report.replays {
        let how = match &replay.problem {
            Some(problem) => problem.clone(),
            None => format!("{} beats, up to its end", replay.beats),
        };
        text.push_str(&format!("replay \"{}\": {how}\n", replay.title));
    }
    problems(&mut text, &report.notices, &report.diagnostics);
    if !report.complete {
        text.push_str(
            "There is more than was tried: what was not reached may still be reachable\n",
        );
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
