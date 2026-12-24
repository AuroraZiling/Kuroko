//! `kuroko i18n extract`.

use std::{collections::BTreeSet, fs, path::Path};

use anyhow::bail;
use kuroko_project::{is_language, translation_file};
use kuroko_tools::{Finding, Game, files};
use serde::Serialize;

use crate::output::{self, Outcome, Output};

#[derive(Default, Serialize)]
struct Report {
    ok: bool,
    /// The files of translations, by language.
    files: Vec<Extracted>,
    /// The scenes with texts that have no id yet.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unfrozen: Vec<Unfrozen>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    diagnostics: Vec<Finding>,
}

#[derive(Serialize)]
struct Extracted {
    language: String,
    file: String,
    /// Whether the file is new or has other texts now.
    changed: bool,
    /// Whether players can choose the language.
    offered: bool,
    texts: usize,
    translated: usize,
    missing: usize,
    /// Translated from other words than the script has now.
    outdated: usize,
    /// Translations of what the game no longer says.
    unused: usize,
}

#[derive(Serialize)]
struct Unfrozen {
    file: String,
    texts: usize,
}

pub(crate) fn extract(
    output: &Output,
    dir: &Path,
    languages: &[String],
    menu: bool,
) -> anyhow::Result<Outcome> {
    let game = Game::open(dir)?;
    let project = game.project();
    let locales = &project.manifest.locales;
    let offered: BTreeSet<&String> = locales
        .supported
        .iter()
        .filter(|language| **language != locales.default)
        .collect();
    let languages: BTreeSet<&String> = match languages {
        // The words of the menus are the scripts' language's too.
        [] if menu && offered.is_empty() => BTreeSet::from([&locales.default]),
        [] => offered.clone(),
        languages => languages.iter().collect(),
    };
    if languages.is_empty() {
        bail!(
            "the game has no other language: add one to `locales.supported` in `kuroko.json`, or name one with `--lang`"
        );
    }
    for language in &languages {
        if !is_language(language) {
            bail!("`{language}` is not a language's tag like `ja` or `zh-CN`");
        }
        if **language == locales.default && !menu {
            bail!(
                "`{language}` is the language of the scripts: there is nothing to translate but the menus, with `--menu`"
            );
        }
    }
    // A file that cannot be read would lose texts here, or its translations.
    let lost = |file: &str| {
        !file.starts_with("locales/")
            || languages.iter().any(|language| {
                translation_file(language) == file && project.translation(language).is_none()
            })
    };
    let broken = game.errors().into_iter();
    let broken = broken.filter(|error| error.code == "KRK-E001" && lost(&error.file));
    let mut report = Report {
        diagnostics: broken.collect(),
        ..Report::default()
    };
    let mut unfrozen = project.unfrozen_texts();
    if languages
        .iter()
        .all(|language| **language == locales.default)
    {
        // The menus need no ids.
        unfrozen.clear();
    }
    report
        .unfrozen
        .extend(unfrozen.into_iter().map(|(file, texts)| Unfrozen {
            file: file.to_owned(),
            texts,
        }));
    report.ok = report.diagnostics.is_empty() && report.unfrozen.is_empty();
    if report.ok {
        for language in languages {
            let mut translation = project.extract(language);
            if menu {
                translation.add_menu();
            }
            let file = translation_file(language);
            let path = dir.join(&file);
            let text = serde_json::to_string_pretty(&translation)? + "\n";
            // Git may have given the file the line ends of Windows.
            let old = fs::read_to_string(&path).map(|old| old.replace("\r\n", "\n"));
            let changed = !old.is_ok_and(|old| old == text);
            if changed {
                files::write(&path, &text)?;
            }
            let progress = translation.progress();
            report.files.push(Extracted {
                language: language.clone(),
                file,
                changed,
                offered: offered.contains(language) || *language == locales.default,
                texts: progress.texts,
                translated: progress.texts - progress.missing,
                missing: progress.missing,
                outdated: progress.outdated,
                unused: translation.unused.len(),
            });
        }
    }
    output.result(&report, lines)?;
    Ok(Outcome::of(report.ok))
}

fn lines(report: &Report) -> String {
    if !report.diagnostics.is_empty() {
        return output::findings(&report.diagnostics);
    }
    let mut text = String::new();
    for scene in &report.unfrozen {
        text.push_str(&format!("{}: {} without an id\n", scene.file, scene.texts));
    }
    if !report.unfrozen.is_empty() {
        text.push_str("Translations hold on to ids: run `kuroko freeze-ids` first");
    }
    for file in &report.files {
        text.push_str(&format!(
            "{}: {} of {} texts translated",
            file.file, file.translated, file.texts
        ));
        if file.outdated > 0 {
            text.push_str(&format!(", {} from older words", file.outdated));
        }
        if file.unused > 0 {
            text.push_str(&format!(", {} put aside", file.unused));
        }
        text.push('\n');
        if !file.offered {
            text.push_str(&format!(
                "  Players cannot choose it until `locales.supported` in `kuroko.json` has `{}`\n",
                file.language
            ));
        }
    }
    text
}
