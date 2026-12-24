//! `kuroko keys`, `kuroko export --patch-from` and `kuroko release`: what
//! players of a finished game get.

use std::path::{Path, PathBuf};

use kuroko_tools::{keys, patch, release};

use crate::{
    export::{Target, megabytes, weights},
    output::{self, Outcome, Output},
};

pub(crate) fn keys(output: &Output, path: &Path) -> anyhow::Result<Outcome> {
    let report = keys::run(path)?;
    output.result(&report, |report| {
        let keys::Report {
            secret,
            public,
            public_key,
        } = report;
        format!(
            "Made {secret} and {public}\n\
             Write this into kuroko.json:\n  \"updates\": {{ \"public_key\": \"{public_key}\" }}\n\
             Keep {secret} to yourself, and a copy of it in a safe place: whoever has it can change \
             the game of every player, and without it nobody can."
        )
    })?;
    Ok(Outcome::Clean)
}

pub(crate) fn patch(
    output: &Output,
    dir: &Path,
    options: &patch::Options,
    out: &Path,
) -> anyhow::Result<Outcome> {
    let report = patch::run(&|step| output.step(step), dir, options, out)?;
    output.result(&report, |report| {
        let Some(pack) = &report.pack else {
            return output::findings(&report.diagnostics);
        };
        let mut text = weights(&report.assets, None);
        for file in &report.texts {
            text.push_str(&format!("  changes {file}\n"));
        }
        for file in &pack.removed {
            text.push_str(&format!("  removes {file}\n"));
        }
        let (out, size) = (&report.out, megabytes(report.bytes));
        text.push_str(&format!(
            "Made the pack `{}` for version {} in {out}: {size}\n\
             Players put the folder into `packs/` beside the game.",
            pack.id, pack.fits
        ));
        text
    })?;
    Ok(Outcome::of(report.ok))
}

pub(crate) fn release(
    output: &Output,
    dir: &Path,
    targets: Vec<Target>,
    key: Option<PathBuf>,
    notes: Option<PathBuf>,
    base_url: Option<String>,
    out: &Path,
) -> anyhow::Result<Outcome> {
    let options = release::Options {
        targets: targets.into_iter().map(Into::into).collect(),
        key,
        notes,
        base_url,
    };
    let report = release::run(&|step| output.step(step), dir, &options, out)?;
    output.result(&report, |report| {
        if !report.ok {
            return output::findings(&report.diagnostics);
        }
        let mut text = String::new();
        for archive in &report.archives {
            text.push_str(&format!("  {}  {}\n", archive.file, megabytes(archive.bytes)));
            for patch in &archive.patches {
                let size = megabytes(patch.bytes);
                text.push_str(&format!("    from {}: {}  {size}\n", patch.from, patch.file));
            }
        }
        let (version, out) = (&report.version, &report.out);
        text.push_str(&format!("Version {version} is in {out}. "));
        text.push_str(match report.announced {
            true => {
                "Upload its files, `latest.json` and `latest.json.sig` last: then players hear of it."
            }
            false => "Players do not hear of it by themselves: `kuroko.json` has no `updates`.",
        });
        text
    })?;
    Ok(Outcome::of(report.ok))
}
