//! `kuroko check`.

use std::path::Path;

use kuroko_tools::{report::Check, ui::UiCheck};

use crate::output::{self, Outcome, Output};

pub(crate) fn run(output: &Output, dir: &Path) -> anyhow::Result<Outcome> {
    let report = Check::run(dir)?;
    output.result(&report, |report| {
        let mut text = output::findings(&report.diagnostics);
        if let UiCheck::Skipped { reason } = &report.ui {
            text.push_str(&format!("\nThe screens in ui/ were not checked: {reason}"));
        }
        text
    })?;
    Ok(Outcome::of(report.ok))
}
