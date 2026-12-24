//! Having a game spoken: what each voice actor is to say, and taking in what
//! they recorded.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, anyhow, ensure};
use kuroko_project::{AssetKind, Project, VoiceLine};
use serde::Serialize;
use serde_json::Value;

use crate::{change, exchange, files, import};

/// What one character says, for whoever speaks them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sheet {
    /// The character's id; `None` for the narrator.
    pub speaker: Option<String>,
    /// The name players see.
    pub name: String,
    /// How many of the lines have a recording.
    pub recorded: usize,
    /// The lines, in the order of the scripts.
    pub lines: Vec<VoiceLine>,
}

/// The lines of the game in `language`, or in that of the scripts, by who says
/// them: first who has the most.
pub fn sheets(project: &Project, language: Option<&str>) -> Vec<Sheet> {
    let mut sheets: BTreeMap<Option<String>, Sheet> = BTreeMap::new();
    for line in project.voice_lines(language) {
        let sheet = sheets.entry(line.speaker.clone()).or_insert_with(|| Sheet {
            speaker: line.speaker.clone(),
            name: line.name.clone().unwrap_or_else(|| "Narrator".to_owned()),
            recorded: 0,
            lines: Vec::new(),
        });
        sheet.recorded += usize::from(line.clip.is_some());
        sheet.lines.push(line);
    }
    let mut sheets: Vec<_> = sheets.into_values().collect();
    sheets.sort_by_key(|sheet| std::cmp::Reverse(sheet.lines.len()));
    sheets
}

/// Which lines go into the files.
#[derive(Debug, Clone, Default)]
pub struct Wanted {
    /// Only what these say, by id; everybody but the narrator without any.
    pub speakers: Vec<String>,
    /// Only what has no recording yet.
    pub missing: bool,
}

/// What was written for a recording.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Written {
    /// The character's id.
    pub speaker: Option<String>,
    /// How many lines there are.
    pub lines: usize,
    /// The table and the page to read from.
    pub files: Vec<PathBuf>,
}

/// Writes for each character a table and a page to read from into `folder`.
pub fn write(
    project: &Project,
    language: Option<&str>,
    wanted: &Wanted,
    folder: &Path,
) -> anyhow::Result<Vec<Written>> {
    known_language(project, language)?;
    let sheets = sheets(project, language);
    let known = |id: &String| {
        sheets
            .iter()
            .any(|sheet| sheet.speaker.as_ref() == Some(id))
    };
    let unknown = wanted.speakers.iter().find(|id| !known(id));
    ensure!(
        unknown.is_none(),
        "nobody called `{}` says anything",
        unknown.map_or("", String::as_str)
    );
    let asked = |sheet: &Sheet| match wanted.speakers.is_empty() {
        true => sheet.speaker.is_some() || sheet.lines.iter().any(|line| line.wanted),
        false => sheet
            .speaker
            .as_ref()
            .is_some_and(|id| wanted.speakers.contains(id)),
    };
    let mut written = Vec::new();
    for mut sheet in sheets.iter().filter(|sheet| asked(sheet)).cloned() {
        sheet
            .lines
            .retain(|line| !line.text.is_empty() && !(wanted.missing && line.clip.is_some()));
        if sheet.lines.is_empty() {
            continue;
        }
        ensure!(
            sheet.lines.iter().all(|line| line.key.is_some()),
            "some lines have no id yet, and recordings are told apart by ids: run `kuroko freeze-ids` first"
        );
        let name = import::slug(sheet.speaker.as_deref().unwrap_or("narrator"));
        let (table, page) = (
            folder.join(format!("{name}.csv")),
            folder.join(format!("{name}.html")),
        );
        files::write(&table, table_of(&sheet))?;
        files::write(&page, page_of(&sheet, project, language))?;
        written.push(Written {
            speaker: sheet.speaker,
            lines: sheet.lines.len(),
            files: vec![table, page],
        });
    }
    Ok(written)
}

fn known_language(project: &Project, language: Option<&str>) -> anyhow::Result<()> {
    if let Some(language) = language {
        exchange::readable(project, language)?;
    }
    let own = &project.manifest.locales.default;
    let known =
        language.is_none_or(|language| language == own || project.translation(language).is_some());
    ensure!(
        known,
        "the game is not translated into `{}`",
        language.unwrap_or_default()
    );
    Ok(())
}

/// What a take is to be called: the end of the key.
fn take_name(line: &VoiceLine) -> &str {
    let key = line.key.as_deref().unwrap_or_default();
    line.id
        .as_deref()
        .unwrap_or_else(|| key.rsplit('/').next().unwrap_or(key))
}

fn table_of(sheet: &Sheet) -> String {
    let first = format!("kuroko {}", exchange::EXCHANGE_VERSION);
    let head = [
        first.as_str(),
        "scene",
        "where",
        "before",
        "expression",
        "text",
        "state",
    ];
    let mut file = format!("\u{feff}{}", exchange::csv_line(&head));
    for line in &sheet.lines {
        file += &exchange::csv_line(&[
            take_name(line),
            &line.scene_title,
            &format!("{}:{}", line.file, line.line),
            line.before.as_deref().unwrap_or_default(),
            line.expression.as_deref().unwrap_or_default(),
            &line.text,
            if line.clip.is_some() {
                "recorded"
            } else {
                "missing"
            },
        ]);
    }
    file
}

fn page_of(sheet: &Sheet, project: &Project, language: Option<&str>) -> String {
    let escaped = |text: &str| {
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
            .replace('\n', "<br>")
    };
    let name = escaped(&sheet.name);
    let title = escaped(&project.manifest.title);
    let tag = language.unwrap_or(&project.manifest.locales.default);
    let mut page = format!(
        "<!doctype html>\n<html lang=\"{}\">\n<meta charset=\"utf-8\">\n<title>{name} – {title}</title>\n\
         <style>\nbody {{ font: 12pt/1.5 sans-serif; max-width: 46em; margin: 2em auto; color: #111; background: #fff }}\n\
         h2 {{ margin-top: 2em }}\n.line {{ break-inside: avoid; border-top: 1px solid #ccc; padding: .6em 0 }}\n\
         .before, .id {{ color: #666; font-size: 9pt }}\n.text {{ font-size: 14pt }}\n</style>\n<h1>{name}</h1>\n<p>{title}</p>\n",
        escaped(tag)
    );
    let mut scene = "";
    for line in &sheet.lines {
        if line.scene != scene {
            scene = &line.scene;
            let _ = writeln!(page, "<h2>{}</h2>", escaped(&line.scene_title));
        }
        page += "<div class=\"line\">\n";
        if let Some(before) = &line.before {
            let _ = writeln!(page, "<div class=\"before\">{}</div>", escaped(before));
        }
        let _ = writeln!(page, "<div class=\"text\">{}</div>", escaped(&line.text));
        let how = line.expression.as_deref();
        let how = how.map(|how| format!(" · {}", escaped(how)));
        let _ = writeln!(
            page,
            "<div class=\"id\">{}{}</div>\n</div>",
            escaped(take_name(line)),
            how.unwrap_or_default()
        );
    }
    page + "</html>\n"
}

/// What taking recordings in did.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Takes {
    /// Whether every recording belongs to a line.
    pub ok: bool,
    /// The recordings that are in the game now, by the key of their voice.
    pub taken: BTreeMap<String, String>,
    /// Those there is a later take of.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub earlier: Vec<String>,
    /// Those that belong to no line.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unknown: Vec<String>,
    /// How many lines that are to have a voice are still without one.
    pub missing: usize,
    /// Whether `audio.auto_voice` had to be turned on, for lines to find their
    /// voices.
    pub turned_on: bool,
}

/// The name of a take without its number, and that: `ch01_003_take2` and
/// `ch01_003 (2)` are the second of `ch01_003`.
fn numbered(name: &str) -> Option<(&str, u32)> {
    let name = name.trim_end().trim_end_matches(')').trim_end();
    let digits = name.len() - name.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (rest, number) = name.split_at(name.len() - digits);
    let number = number.parse().ok()?;
    let rest = rest.trim_end_matches(['_', '-', ' ', '(', '.', '#']);
    let without = ["take", "Take", "TAKE", "t", "T"].iter().find_map(|word| {
        let rest = rest.strip_suffix(word)?;
        rest.ends_with(['_', '-', ' ', '.'])
            .then(|| rest.trim_end_matches(['_', '-', ' ', '.']))
    });
    Some((without.unwrap_or(rest), number))
}

/// Takes the recordings `from` into the game at `root`: files, and folders with
/// all that is in them. A recording is called after the id of its line or the voice that the
/// script names; of several takes the one with the highest number counts.
pub fn take(
    root: &Path,
    project: &Project,
    language: Option<&str>,
    from: &[PathBuf],
) -> anyhow::Result<Takes> {
    known_language(project, language)?;
    let language = language.filter(|language| **language != project.manifest.locales.default);
    let lines = project.voice_lines(language);
    // By everything a file may be called.
    let mut names: BTreeMap<String, &VoiceLine> = BTreeMap::new();
    for line in &lines {
        let Some(key) = &line.key else { continue };
        let by_id = line
            .id
            .iter()
            .flat_map(|id| [id.clone(), format!("{}/{id}", line.scene)]);
        let last = key.rsplit('/').next().unwrap_or(key).to_owned();
        for name in by_id.chain([key.clone(), last]) {
            names.entry(name.to_lowercase()).or_insert(line);
        }
    }
    // By the key: the number of the take, its file, what to call it, its line.
    let mut found: BTreeMap<&str, (u32, PathBuf, String, &VoiceLine)> = BTreeMap::new();
    let mut takes = Takes::default();
    let mut files = Vec::new();
    for from in from {
        match from
            .parent()
            .zip(from.file_name())
            .filter(|_| from.is_file())
        {
            Some((folder, name)) => files.push((folder, PathBuf::from(name))),
            None => files.extend(files::list(from)?.into_iter().map(|file| (&**from, file))),
        }
    }
    for (folder, file) in files {
        if !import::accepts(AssetKind::Voice, &file) {
            continue;
        }
        let shown = files::slashes(&file);
        let stem = shown.rsplit_once('.').map_or(&*shown, |(stem, _)| stem);
        let stem = stem.to_lowercase();
        // The folders before it may say the scene; else its name is enough.
        let look = |stem: &str| {
            let mut rest = stem;
            loop {
                if let Some(line) = names.get(rest) {
                    return Some(*line);
                }
                rest = rest.split_once('/')?.1;
            }
        };
        let line = look(&stem).map(|line| (line, 0)).or_else(|| {
            let (name, number) = numbered(&stem)?;
            Some((look(name)?, number))
        });
        let Some((line, number)) = line else {
            takes.unknown.push(shown);
            continue;
        };
        let key = line.key.as_deref().unwrap_or_default();
        let path = folder.join(&file);
        match found.get(key) {
            Some((other, ..)) if *other >= number => takes.earlier.push(shown),
            _ => {
                if let Some((_, _, before, _)) = found.insert(key, (number, path, shown, line)) {
                    takes.earlier.push(before);
                }
            }
        }
    }
    let found = found.into_values().map(|(_, from, _, line)| (line, from));
    settle(root, project, language, found.collect(), &mut takes)?;
    let taken: BTreeSet<&str> = takes.taken.keys().map(String::as_str).collect();
    takes.missing = lines
        .iter()
        .filter(|line| {
            let there = line.key.as_deref().is_some_and(|key| taken.contains(key));
            line.wanted && line.clip.is_none() && !there
        })
        .count();
    takes.ok = takes.unknown.is_empty();
    Ok(takes)
}

/// Takes the recording `from` of the line with the key `key`, whatever it is
/// called.
pub fn take_one(
    root: &Path,
    project: &Project,
    language: Option<&str>,
    key: &str,
    from: &Path,
) -> anyhow::Result<Takes> {
    known_language(project, language)?;
    let language = language.filter(|language| **language != project.manifest.locales.default);
    let lines = project.voice_lines(language);
    let line = lines.iter().find(|line| line.key.as_deref() == Some(key));
    let line = line.with_context(|| format!("no line has the voice `{key}`"))?;
    let mut takes = Takes::default();
    settle(
        root,
        project,
        language,
        vec![(line, from.to_owned())],
        &mut takes,
    )?;
    takes.ok = true;
    Ok(takes)
}

/// Puts recordings where their lines find them.
fn settle(
    root: &Path,
    project: &Project,
    language: Option<&str>,
    found: Vec<(&VoiceLine, PathBuf)>,
    takes: &mut Takes,
) -> anyhow::Result<()> {
    let mut named = Vec::new();
    let mut by_id = false;
    for (line, from) in found {
        let key = line.key.as_deref().unwrap_or_default();
        let id = line.id.as_deref();
        let file = import::import(root, AssetKind::Voice, key, &from)?;
        takes.taken.insert(key.to_owned(), file);
        if line.to_name {
            named.extend(id.map(|id| (id, key)));
        } else {
            by_id |= id.is_some_and(|id| key.ends_with(&format!("{}/{id}", line.scene)));
        }
    }
    if let Some(language) = language.filter(|_| !named.is_empty()) {
        let mut translation = project.extract(language);
        for (id, key) in named {
            if let Some(beat) = translation.beats.get_mut(id) {
                beat.voice = Some(key.to_owned());
            }
        }
        exchange::save(root, &translation)?;
    }
    if by_id && !project.manifest.audio.auto_voice {
        let path = root.join("kuroko.json");
        let text = fs::read_to_string(&path).context("cannot read `kuroko.json`")?;
        let on = Value::Bool(true);
        let path_to = ["audio", "auto_voice"];
        let edited = change::manifest(&text.replace("\r\n", "\n"), &path_to, Some(&on));
        let edited = edited.map_err(|error| anyhow!("kuroko.json: {error}"))?;
        files::write_changed(&path, edited)?;
        takes.turned_on = true;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MANIFEST: &str = r#"{
  "schema_version": 1,
  "id": "a.b",
  "title": "T",
  "version": "1",
  "entry_scene": "a",
  "locales": { "default": "en", "supported": ["en", "ja"] }
}
"#;
    const SCENE: &str = "---\ntitle: The Hill\n---\n## start\n<!-- @id a_001 -->\nIt is late.\n\n<!-- @id a_002 -->\n**Rin** (shy): You {wave}came{/wave}.\n\n\
                         <!-- @id a_003 -->\n**Rin** (voice=laugh): Ha!\n\n<!-- @id a_004 -->\n**Rin**: Good.\n\n@ending x\n";

    fn game() -> (tempfile::TempDir, Project) {
        let game = tempfile::tempdir().expect("a folder");
        let write = |file: &str, text: &str| {
            files::write(&game.path().join(file), text).expect("written");
        };
        write("kuroko.json", MANIFEST);
        write("scenes/a.scene.md", SCENE);
        write(
            "characters/rin.yaml",
            "id: rin\nname: Rin\nvoiced: true\nexpressions:\n  shy:\n    placeholder: \"x\"\n",
        );
        let project = load(game.path());
        (game, project)
    }

    fn load(root: &Path) -> Project {
        crate::Game::open(root).expect("a game").loaded.project
    }

    #[test]
    fn each_voice_gets_what_to_read() {
        let (_game, project) = game();
        let folder = tempfile::tempdir().expect("a folder");
        let written = write(&project, None, &Wanted::default(), folder.path()).expect("written");
        assert_eq!(written.len(), 1, "the narrator has no voice");
        assert_eq!(
            (written[0].speaker.as_deref(), written[0].lines),
            (Some("rin"), 3)
        );
        let table = fs::read_to_string(&written[0].files[0]).expect("a table");
        let rows = exchange::read_csv(&table);
        assert_eq!(
            rows[1],
            [
                "a_002",
                "The Hill",
                "scenes/a.scene.md:9",
                "It is late.",
                "shy",
                "You came.",
                "missing"
            ]
        );
        let page = fs::read_to_string(&written[0].files[1]).expect("a page");
        assert!(
            page.contains("Rin: Ha!") && page.contains("a_004"),
            "{page}"
        );
        let nobody = Wanted {
            speakers: vec!["mio".to_owned()],
            ..Wanted::default()
        };
        assert!(write(&project, None, &nobody, folder.path()).is_err());
    }

    #[test]
    fn takes_find_their_lines() {
        let (game, project) = game();
        let folder = tempfile::tempdir().expect("a folder");
        for take in [
            "Rin/a_002_take1.ogg",
            "Rin/A_002_take3.wav",
            "a_002 (2).ogg",
            "laugh.ogg",
            "a_009.ogg",
            "notes.txt",
        ] {
            files::write(&folder.path().join(take), take).expect("written");
        }
        let takes = take(game.path(), &project, None, &[folder.path().to_owned()]).expect("taken");
        let voices = |takes: &Takes| takes.taken.values().cloned().collect::<Vec<_>>();
        assert_eq!(
            voices(&takes),
            [
                "assets/audio/voice/a/a_002.wav",
                "assets/audio/voice/laugh.ogg"
            ]
        );
        assert_eq!(takes.unknown, ["a_009.ogg"]);
        assert_eq!(takes.earlier.len(), 2);
        assert!(takes.turned_on && !takes.ok);
        assert_eq!(takes.missing, 1);
        let project = load(game.path());
        assert!(project.manifest.audio.auto_voice);
        let sheets = sheets(&project, None);
        assert_eq!((sheets[0].name.as_str(), sheets[0].recorded), ("Rin", 2));

        // In another language a voice that the script names is named there too.
        let mut project = project;
        let made = project.extract("ja");
        files::write(
            &game.path().join("locales/ja.json"),
            exchange::file_of(&made),
        )
        .expect("written");
        project.put_translation(made);
        let takes = take(
            game.path(),
            &project,
            Some("ja"),
            &[folder.path().to_owned()],
        )
        .expect("taken");
        assert_eq!(
            voices(&takes),
            [
                "assets/audio/voice/ja/a/a_002.wav",
                "assets/audio/voice/ja/laugh.ogg"
            ]
        );
        let project = load(game.path());
        let voice = &project.translation("ja").expect("it is there").beats["a_003"].voice;
        assert_eq!(voice.as_deref(), Some("ja/laugh"));
        assert_eq!(super::sheets(&project, Some("ja"))[0].recorded, 2);
    }

    #[test]
    fn numbers_of_takes() {
        assert_eq!(numbered("a_003_take2"), Some(("a_003", 2)));
        assert_eq!(numbered("a_003 (4)"), Some(("a_003", 4)));
        assert_eq!(numbered("a_003-12"), Some(("a_003", 12)));
        assert_eq!(numbered("laugh"), None);
    }
}
