//! `kuroko check`.

use std::path::Path;

use kuroko_project::UnresolvedAsset;
use serde::Serialize;

use crate::output::{self, Outcome, Output};
use kuroko_tools::Finding;
use kuroko_tools::Game;
use kuroko_tools::ui::{UiCheck, UiProject};

#[derive(Serialize)]
struct Report {
    ok: bool,
    errors: usize,
    warnings: usize,
    diagnostics: Vec<Finding>,
    /// The assets still to be made, each with what the script says of it.
    unresolved_assets: Vec<UnresolvedAsset>,
    /// Whether the game's own screens were checked too.
    ui: UiCheck,
}

pub(crate) fn run(output: &Output, dir: &Path) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    let mut diagnostics = game.findings();
    let ui = match UiProject::prepare(&game, dir)? {
        Some(ui) => {
            let (found, check) = ui.check()?;
            diagnostics.extend(found);
            check
        }
        None => UiCheck::None,
    };
    let errors = diagnostics
        .iter()
        .filter(|finding| finding.is_error())
        .count();
    let report = Report {
        ok: errors == 0,
        errors,
        warnings: diagnostics.len() - errors,
        diagnostics,
        unresolved_assets: game.report.unresolved,
        ui,
    };
    output.result(&report, |report| {
        let mut text = output::findings(&report.diagnostics);
        if let UiCheck::Skipped { reason } = &report.ui {
            text.push_str(&format!("\nThe screens in ui/ were not checked: {reason}"));
        }
        text
    })?;
    Ok(Outcome::of(report.ok))
}
