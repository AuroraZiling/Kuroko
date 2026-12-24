//! `kuroko voice`: what is to be recorded, and taking it in.

use std::path::Path;

use kuroko_tools::{
    Game,
    voices::{self, Takes, Wanted, Written},
};
use serde::Serialize;

use crate::output::{Outcome, Output};

#[derive(Serialize)]
struct Report {
    ok: bool,
    /// The files for each voice actor.
    speakers: Vec<Written>,
}

pub(crate) fn script(
    output: &Output,
    dir: &Path,
    language: Option<&str>,
    wanted: &Wanted,
    out: &Path,
) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    let speakers = voices::write(game.project(), language, wanted, out)?;
    let report = Report { ok: true, speakers };
    output.result(&report, |report| {
        let mut text = String::new();
        for written in &report.speakers {
            let files = written.files.iter().map(|file| file.display().to_string());
            let files = files.collect::<Vec<_>>().join(", ");
            text.push_str(&format!("{files}: {} lines\n", written.lines));
        }
        if report.speakers.is_empty() {
            text.push_str("There is nothing to record");
        }
        text
    })?;
    Ok(Outcome::Clean)
}

pub(crate) fn import(
    output: &Output,
    dir: &Path,
    language: Option<&str>,
    from: &Path,
) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    let takes = voices::take(dir, game.project(), language, &[from.to_owned()])?;
    output.result(&takes, lines)?;
    Ok(Outcome::of(takes.ok))
}

fn lines(takes: &Takes) -> String {
    let mut text = String::new();
    for file in &takes.unknown {
        text.push_str(&format!("{file}: belongs to no line\n"));
    }
    for file in &takes.earlier {
        text.push_str(&format!("{file}: there is a later take\n"));
    }
    if takes.turned_on {
        text.push_str("kuroko.json: `audio.auto_voice` is on now, so that lines find them\n");
    }
    text.push_str(&format!(
        "{} recordings taken in, {} still missing",
        takes.taken.len(),
        takes.missing
    ));
    text
}
