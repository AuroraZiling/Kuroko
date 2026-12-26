//! Translations out to a spreadsheet or a translator's program, and back.
//!
//! Both formats hold one entry for each text with its
//! [`key`](TextRow::key). What comes back is found by that key, whatever its
//! order; what is not there stays as it is.

mod csv;
mod po;

use std::{collections::HashMap, fs, path::Path};

use anyhow::{Context as _, anyhow, bail, ensure};
use kuroko_project::{
    Project, TextKind, TextRow, TextState, Translation, is_language, translation_file,
};
use serde::Serialize;

use crate::files;

pub(crate) use csv::line as csv_line;
#[cfg(test)]
pub(crate) use csv::read as read_csv;

/// The version of both formats: the first column of a table is called
/// `kuroko 1`, and a PO file has it in its header.
pub const EXCHANGE_VERSION: u32 = 1;

/// How translations are exchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// A table for a spreadsheet.
    Csv,
    /// The format of gettext.
    Po,
}

impl Format {
    /// The format of the file `path`, by its name.
    pub fn of(path: &Path) -> anyhow::Result<Self> {
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        match extension.to_ascii_lowercase().as_str() {
            "csv" | "tsv" => Ok(Self::Csv),
            "po" | "pot" => Ok(Self::Po),
            _ => bail!(
                "translations are exchanged as `.csv` or `.po`, not as `{}`",
                path.display()
            ),
        }
    }
}

/// An entry that came back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Entry {
    key: String,
    /// What it is a translation of, where the file says so.
    source: Option<String>,
    text: String,
    /// Whether somebody says that it is right now.
    done: bool,
}

/// What taking translations in did.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Taken {
    /// Whether nothing is wrong with what came in.
    pub ok: bool,
    /// How many texts have another translation now.
    pub changed: usize,
    /// How many were said to be right although the game's words had changed.
    pub confirmed: usize,
    /// How many came back as they were.
    pub unchanged: usize,
    /// How many are still without a translation in the file.
    pub empty: usize,
    /// Those made from words the game no longer says. They are taken in, and
    /// marked.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outdated: Vec<String>,
    /// Those of texts the game does not have.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    /// What is wrong with those that changed. They are taken in as they are.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub problems: Vec<Problem>,
}

/// Something wrong with a translation that came in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    /// The text's key.
    pub key: String,
    /// What is wrong.
    pub message: String,
}

fn place(row: &TextRow) -> String {
    match (&row.file, row.line) {
        (Some(file), Some(line)) => format!("{file}:{line}"),
        _ => match row.kind {
            TextKind::Name => "a name",
            TextKind::Title => "a title",
            TextKind::Hud => "a value on screen",
            TextKind::Hint => "why an option cannot be chosen",
            TextKind::Glossary => "the glossary",
            TextKind::Record => "a record",
            TextKind::Menu => "the player's menus",
            TextKind::Line | TextKind::Option => "",
        }
        .to_owned(),
    }
}

fn state(row: &TextRow) -> &'static str {
    match row.state {
        TextState::Missing => "missing",
        TextState::Outdated => "outdated",
        TextState::Done => "done",
    }
}

/// Checks that nothing is lost when the file of `language` is written anew.
pub fn readable(project: &Project, language: &str) -> anyhow::Result<()> {
    ensure!(
        !project
            .damaged_translations()
            .any(|damaged| damaged == language),
        "`{}` cannot be read, and has to be mended first: `kuroko check` says where",
        translation_file(language)
    );
    Ok(())
}

/// Checks that `language` is one the game can be translated into now.
fn translatable(project: &Project, language: &str) -> anyhow::Result<()> {
    ensure!(
        is_language(language),
        "`{language}` is not a language's tag like `ja` or `zh-CN`"
    );
    ensure!(
        language != project.manifest.locales.default,
        "`{language}` is the language of the scripts"
    );
    readable(project, language)?;
    let unfrozen: usize = project.unfrozen_texts().values().sum();
    ensure!(
        unfrozen == 0,
        "{unfrozen} texts have no id yet, and translations hold on to ids: run `kuroko freeze-ids` first"
    );
    Ok(())
}

/// Every text of the game with its translation into `language`, as a file of
/// this format.
pub fn write(project: &Project, language: &str, format: Format) -> anyhow::Result<String> {
    translatable(project, language)?;
    let rows = project.text_rows(language);
    Ok(match format {
        Format::Csv => csv::write(&rows),
        Format::Po => po::write(&rows, project, language),
    })
}

/// The translation into `language` with what the file `from` has.
pub fn take(
    project: &Project,
    language: &str,
    from: &Path,
) -> anyhow::Result<(Translation, Taken)> {
    translatable(project, language)?;
    let format = Format::of(from)?;
    let name = || format!("cannot take over “{}”", from.display());
    let text = decode(&fs::read(from).with_context(name)?).with_context(name)?;
    let entries = match format {
        Format::Csv => csv::entries(&text),
        Format::Po => po::entries(&text),
    };
    Ok(merge(project, language, entries.with_context(name)?))
}

/// The text of a file, in the encodings that spreadsheets write.
fn decode(bytes: &[u8]) -> anyhow::Result<String> {
    let wide = |bytes: &[u8], read: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = bytes.as_chunks().0.iter().copied().map(read).collect();
        String::from_utf16(&units).map_err(|_| anyhow!("its text cannot be read"))
    };
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes)?,
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes)?,
        [0xEF, 0xBB, 0xBF, rest @ ..] | rest => str::from_utf8(rest)
            .context("it is not in UTF-8: save it as “CSV UTF-8” from the spreadsheet")?
            .to_owned(),
    };
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}

fn merge(project: &Project, language: &str, entries: Vec<Entry>) -> (Translation, Taken) {
    let rows = project.text_rows(language);
    let known: HashMap<&str, &TextRow> = rows.iter().map(|row| (row.key.as_str(), row)).collect();
    let mut translation = project.extract(language);
    let mut taken = Taken::default();
    let mut new = Vec::new();
    for entry in entries {
        let text = entry.text.trim();
        let Some(row) = known.get(entry.key.as_str()) else {
            if !text.is_empty() {
                taken.unknown.push(entry.key);
            }
            continue;
        };
        if text.is_empty() {
            taken.empty += 1;
            continue;
        }
        let other = entry.source.filter(|source| *source != row.source);
        if text == row.text {
            if row.was.is_some() && entry.done && other.is_none() {
                translation.confirm(&entry.key);
                taken.confirmed += 1;
            } else {
                taken.unchanged += 1;
            }
            continue;
        }
        translation.take(&entry.key, text);
        taken.changed += 1;
        if let Some(source) = other {
            translation.doubt(&entry.key, &source);
            taken.outdated.push(entry.key.clone());
        }
        new.push(entry.key);
    }
    if !new.is_empty() {
        let mut edited = project.clone();
        edited.put_translation(translation.clone());
        for row in edited.text_rows(language) {
            if new.contains(&row.key) {
                let problems = row.problems.into_iter();
                taken.problems.extend(problems.map(|message| Problem {
                    key: row.key.clone(),
                    message,
                }));
            }
        }
    }
    taken.ok = taken.problems.is_empty() && taken.unknown.is_empty();
    (translation, taken)
}

/// The translation into `language` with `texts`, by their
/// [`key`](TextRow::key).
pub fn take_texts(
    project: &Project,
    language: &str,
    texts: impl IntoIterator<Item = (String, String)>,
) -> anyhow::Result<(Translation, Taken)> {
    translatable(project, language)?;
    let entries = texts.into_iter().map(|(key, text)| Entry {
        key,
        text,
        done: true,
        ..Entry::default()
    });
    Ok(merge(project, language, entries.collect()))
}

/// Writes `translation` into the game at `root`. Whether its file is another
/// one now.
pub fn save(root: &Path, translation: &Translation) -> anyhow::Result<bool> {
    let path = root.join(translation_file(&translation.language));
    let text = file_of(translation);
    // Git may have given the file the line ends of Windows.
    let old = fs::read_to_string(&path).map(|old| old.replace("\r\n", "\n"));
    let changed = !old.is_ok_and(|old| old == text);
    if changed {
        files::write(&path, text)?;
    }
    Ok(changed)
}

/// The file of a translation, as `kuroko i18n extract` writes it too.
pub fn file_of(translation: &Translation) -> String {
    let text = serde_json::to_string_pretty(translation);
    // It has string keys and no failing serializers.
    text.expect("it is JSON") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuroko_project::MemorySource;

    const SCENE: &str = "## start | The Hill\n\n<!-- @id a_001 -->\n**Rin**: You {wave}came{/wave}, {{name}}.\nHm.\n\n\
                         <!-- @id a_002 -->\n\"Quoted\", with a comma; and more.\n\n<!-- @id a_003 -->\n@choice\n- = Yes -> @jump #end\n- No -> @jump #end\n\n## end\n@ending x\n";

    fn game(scene: &str, japanese: Option<&str>) -> Project {
        let mut source = MemorySource::new()
            .with(
                "kuroko.json",
                r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
                     "variables": { "name": { "type": "string", "default": "" } },
                     "locales": { "default": "en", "supported": ["en", "ja"] } }"#,
            )
            .with("characters/rin.yaml", "id: rin\nname: Rin\n")
            .with("scenes/a.scene.md", scene);
        if let Some(japanese) = japanese {
            source = source.with("locales/ja.json", japanese);
        }
        Project::load(&source).expect("it loads").project
    }

    fn back(project: &Project, format: Format, file: &str) -> (Translation, Taken) {
        let entries = match format {
            Format::Csv => csv::entries(file),
            Format::Po => po::entries(file),
        };
        merge(project, "ja", entries.expect("it is read"))
    }

    #[test]
    fn a_file_comes_back_as_it_was() {
        let mut project = game(SCENE, None);
        let mut made = project.extract("ja");
        let line = "{wave}来{/wave}たんだ、{{name}}。\nうん。「\"“”」\\n";
        assert!(made.take("beat:a_001", line));
        assert!(made.take("beat:a_003:0", "=はい\tね"));
        assert!(made.take("name:Rin", "-凛"));
        assert!(!made.take("beat:a_009", "x"));
        project.put_translation(made.clone());
        for format in [Format::Csv, Format::Po] {
            let file = write(&project, "ja", format).expect("a file");
            let (same, taken) = back(&project, format, &file);
            assert_eq!(same, made, "{file}");
            assert_eq!((taken.changed, taken.unchanged, taken.ok), (0, 3, true));

            // Another program gives it to a game that has none of it yet.
            let (same, taken) = back(&game(SCENE, None), format, &file);
            assert_eq!(same, made, "{file}");
            assert_eq!((taken.changed, taken.ok), (3, true));
        }
    }

    #[test]
    fn what_is_lost_on_the_way_is_said() {
        let project = game(SCENE, None);
        let file = "translation,state,kuroko 1,source,my notes\n\
                    来たんだ。,done,beat:a_001,\"You {wave}came{/wave}, {{name}}.\nHm.\",!\n\
                    前の,,beat:a_002,Other words,\n\
                    消えた,,beat:a_099,Gone,\n,,name:Rin,Rin,\n";
        let (made, taken) = back(&project, Format::Csv, file);
        assert_eq!(made.beats["a_001"].text.as_deref(), Some("来たんだ。"));
        let problems: Vec<_> = taken.problems.iter().map(|p| p.message.as_str()).collect();
        assert_eq!(problems, ["leaves out `{{name}}`", "leaves out `{wave}`"]);
        assert_eq!(made.beats["a_002"].was.as_deref(), Some("Other words"));
        assert_eq!(taken.outdated, ["beat:a_002"]);
        assert_eq!(taken.unknown, ["beat:a_099"]);
        assert_eq!((taken.changed, taken.empty, taken.ok), (2, 1, false));
    }

    #[test]
    fn a_damaged_file_is_not_written_over() {
        let project = game(
            SCENE,
            Some("{ \"schema_version\": 1, \"language\": \"ja\","),
        );
        let texts = [("beat:a_001".to_owned(), "来たんだ。".to_owned())];
        let refused = take_texts(&project, "ja", texts).expect_err("it would be lost");
        assert!(refused.to_string().contains("locales/ja.json"), "{refused}");
        assert!(write(&project, "ja", Format::Csv).is_err());
    }

    #[test]
    fn lines_that_changed_are_marked_until_somebody_looked() {
        let mut project = game(SCENE, None);
        let mut made = project.extract("ja");
        made.take("beat:a_002", "引用");
        project.put_translation(made);
        let edited = SCENE.replace("and more", "and less");
        let project = game(&edited, Some(&file_of(&project.extract("ja"))));
        for format in [Format::Csv, Format::Po] {
            let file = write(&project, "ja", format).expect("a file");
            let (same, taken) = back(&project, format, &file);
            assert!(same.beats["a_002"].was.is_some(), "{file}");
            assert_eq!((taken.unchanged, taken.confirmed), (1, 0));
            let looked = match format {
                Format::Csv => file.replace("outdated", "done"),
                Format::Po => file.replace("#, fuzzy\n", ""),
            };
            let (settled, taken) = back(&project, format, &looked);
            assert_eq!(settled.beats["a_002"].was, None);
            assert_eq!(taken.confirmed, 1);
        }
    }

    #[test]
    fn other_encodings_are_read() {
        let wide: Vec<u8> = "\u{feff}kuroko 1\tä\r\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        assert_eq!(decode(&wide).expect("UTF-16"), "kuroko 1\tä\n");
        assert_eq!(decode("\u{feff}a\r\nb".as_bytes()).expect("UTF-8"), "a\nb");
        assert!(decode(&[0xC4, 0xE3]).is_err());
    }
}
