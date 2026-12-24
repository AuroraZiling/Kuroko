//! `kuroko freeze-ids`.

use std::path::Path;

use serde::Serialize;

use crate::output::{self, Outcome, Output};
use kuroko_tools::Finding;
use kuroko_tools::Game;
use kuroko_tools::files;

#[derive(Serialize)]
struct Report {
    ok: bool,
    /// How many beats got an id.
    added: usize,
    /// The scenes that changed.
    files: Vec<Changed>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    diagnostics: Vec<Finding>,
}

#[derive(Serialize)]
struct Changed {
    file: String,
    added: Vec<String>,
}

pub(crate) fn run(output: &Output, dir: &Path) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    // A scene that cannot be read whole would get ids in the wrong places.
    let broken: Vec<_> = game
        .errors()
        .into_iter()
        .filter(|e| e.code == "KRK-E001")
        .collect();
    if !broken.is_empty() {
        let report = Report {
            ok: false,
            added: 0,
            files: Vec::new(),
            diagnostics: broken,
        };
        output.result(&report, |report| output::findings(&report.diagnostics))?;
        return Ok(Outcome::Problems);
    }
    let mut changed = Vec::new();
    for (file, frozen) in game.project().freeze_ids() {
        files::write(&dir.join(&file), &frozen.source)?;
        changed.push(Changed {
            file,
            added: frozen.added,
        });
    }
    let added = changed.iter().map(|file| file.added.len()).sum();
    let report = Report {
        ok: true,
        added,
        files: changed,
        diagnostics: Vec::new(),
    };
    output.result(&report, |report| {
        let mut text = String::new();
        for file in &report.files {
            text.push_str(&format!("{}: {} ids\n", file.file, file.added.len()));
        }
        if report.added == 0 {
            text.push_str("Every beat has an id");
        }
        text
    })?;
    Ok(Outcome::Clean)
}
