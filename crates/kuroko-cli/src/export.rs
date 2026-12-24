//! `kuroko export`.

use std::path::Path;

use clap::ValueEnum;
use kuroko_tools::assets::KindSize;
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
    let Report {
        out, entry, files, ..
    } = report;
    let hint = match report.target {
        player::Target::Web => {
            "Upload the folder to any web host. A page opened from disk cannot load it.".to_owned()
        }
        player::Target::Macos => format!(
            "Sign {out}/{entry} on a Mac before it is given away: macOS opens no app that was changed after it was signed."
        ),
        player::Target::Linux if cfg!(windows) => format!(
            "Give away the archive that `kuroko release` makes: a zip made on Windows does not say that `{entry}` is a program."
        ),
        _ => format!("Open {out}/{entry} to play."),
    };
    let size = megabytes(report.bytes);
    let mut text = weights(&report.assets, Some(report.bytes));
    let left_out = &report.left_out;
    if !left_out.is_empty() {
        const SHOWN: usize = 10;
        let count = left_out.len();
        text.push_str(&format!("Left out, because nothing uses them ({count}):\n"));
        for file in left_out.iter().take(SHOWN) {
            text.push_str(&format!("  {file}\n"));
        }
        if count > SHOWN {
            text.push_str(&format!("  and {} more\n", count - SHOWN));
        }
    }
    format!("{text}Exported to {out}: {files} files, {size}\n{hint}")
}

/// What the assets weigh, kind by kind, and the rest of all the bytes there
/// are in `all`.
pub(crate) fn weights(assets: &[KindSize], all: Option<u64>) -> String {
    let mut text = String::new();
    let mut line = |what: &str, files: usize, bytes: u64, note: &str| {
        let files = if files == 0 {
            String::new()
        } else {
            files.to_string()
        };
        let size = megabytes(bytes);
        text.push_str(format!("  {what:<8} {files:>5}  {size:>9}{note}").trim_end());
        text.push('\n');
    };
    let mut weighed = 0;
    for kind in assets {
        weighed += kind.bytes;
        let note = match kind.bytes < kind.before {
            true => format!("  (was {})", megabytes(kind.before)),
            false => String::new(),
        };
        line(kind.kind, kind.files, kind.bytes, &note);
    }
    if let Some(all) = all {
        line("program", 0, all.saturating_sub(weighed), "");
    }
    text
}

pub(crate) fn megabytes(bytes: u64) -> String {
    match bytes {
        0..100_000 => format!("{:.1} kB", bytes as f64 / 1e3),
        _ => format!("{:.1} MB", bytes as f64 / 1e6),
    }
}
