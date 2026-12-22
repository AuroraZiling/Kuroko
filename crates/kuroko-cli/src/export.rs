//! `kuroko export`.

use std::path::Path;

use clap::ValueEnum;
use kuroko_tools::export::{self, Report};
use kuroko_tools::player;

use crate::output::{self, Outcome, Output};

/// Where the game will run.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Target {
    /// A folder for any web server
    Web,
    /// A folder with a program for Windows
    Windows,
    /// An app for macOS
    Macos,
    /// A folder with a program for Linux
    Linux,
}

impl From<Target> for player::Target {
    fn from(target: Target) -> Self {
        match target {
            Target::Web => Self::Web,
            Target::Windows => Self::Windows,
            Target::Macos => Self::Macos,
            Target::Linux => Self::Linux,
        }
    }
}

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    target: Target,
    out: &Path,
) -> anyhow::Result<Outcome> {
    let report = export::run(&|step| output.step(step), dir, target.into(), out)?;
    output.result(&report, describe)?;
    Ok(Outcome::of(report.ok))
}

fn describe(report: &Report) -> String {
    if !report.ok {
        return output::findings(&report.diagnostics);
    }
    let size = report.bytes as f64 / 1_000_000.0;
    let Report {
        out, entry, files, ..
    } = report;
    let hint = match report.target {
        player::Target::Web => {
            "Upload the folder to any web host. A page opened from disk cannot load it.".to_owned()
        }
        _ => format!("Open {out}/{entry} to play."),
    };
    format!("Exported to {out}: {files} files, {size:.1} MB\n{hint}")
}
