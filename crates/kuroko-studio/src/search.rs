//! Finding words in the script, the characters and the lorebook.
//!
//! The index is a cache in the game's `.cache` folder: it follows the files,
//! and is made again when it cannot be read.

use std::{collections::BTreeMap, fs, path::Path};

use kuroko_project::{BeatKind, ExpressionSource, Project, translation_file};
use rusqlite::{Connection, params, params_from_iter};
use serde::Serialize;

/// The index's file in the game's cache folder.
pub const INDEX: &str = "studio.sqlite";
/// Raised when the tables change.
const VERSION: i64 = 2;

/// A place where the words are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    /// `line`, `character`, `lore`, `glossary` or `text` for a translated one.
    pub kind: String,
    /// What it is known by; nothing for a line.
    pub key: String,
    /// The file.
    pub file: String,
    /// Who says it, or what the page is called.
    pub title: String,
    /// The text around the first word found.
    pub excerpt: String,
    /// The byte the passage starts at in its file.
    pub start: usize,
}

/// What is looked for.
#[derive(Debug, Clone, Copy)]
pub struct Wanted<'a> {
    /// The words, each of which is in what is found.
    pub words: &'a str,
    /// What it is one of.
    pub kinds: &'a [&'a str],
    /// Who says it. Without words that is everything they say.
    pub by: Option<&'a str>,
    /// How many of them.
    pub most: usize,
}

/// The search index.
pub struct Index {
    db: Connection,
}

struct Passage {
    kind: &'static str,
    key: String,
    title: String,
    body: String,
    start: usize,
}

impl Index {
    /// Opens the index in `file`, or starts a new one.
    pub fn open(file: &Path) -> rusqlite::Result<Self> {
        Self::connect(Connection::open(file)?).or_else(|_| {
            // It holds nothing that the game's files do not.
            let _ = fs::remove_file(file);
            Self::connect(Connection::open(file)?)
        })
    }

    /// An index that is not kept.
    pub fn in_memory() -> rusqlite::Result<Self> {
        Self::connect(Connection::open_in_memory()?)
    }

    fn connect(db: Connection) -> rusqlite::Result<Self> {
        let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != VERSION {
            db.execute_batch(&format!(
                "DROP TABLE IF EXISTS files;
                 DROP TABLE IF EXISTS passages;
                 CREATE TABLE files(path TEXT PRIMARY KEY, content TEXT NOT NULL);
                 CREATE VIRTUAL TABLE passages USING fts5(
                     title, body, kind UNINDEXED, file UNINDEXED, start UNINDEXED, key UNINDEXED,
                     tokenize = 'trigram');
                 PRAGMA user_version = {VERSION};"
            ))?;
        }
        Ok(Self { db })
    }

    /// Takes over what changed in `project` since the last time.
    pub fn update(&mut self, project: &Project) -> rusqlite::Result<()> {
        let now = passages(project);
        let known: BTreeMap<String, String> = {
            let mut files = self.db.prepare("SELECT path, content FROM files")?;
            let rows = files.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let change = self.db.transaction()?;
        for path in known.keys().filter(|path| !now.contains_key(*path)) {
            change.execute("DELETE FROM passages WHERE file = ?1", [path])?;
            change.execute("DELETE FROM files WHERE path = ?1", [path])?;
        }
        for (path, passages) in &now {
            let content = fingerprint(passages);
            if known.get(path) == Some(&content) {
                continue;
            }
            change.execute("DELETE FROM passages WHERE file = ?1", [path])?;
            let mut add = change.prepare_cached(
                "INSERT INTO passages(title, body, kind, file, start, key)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for passage in passages {
                let start = passage.start as i64;
                add.execute(params![
                    passage.title,
                    passage.body,
                    passage.kind,
                    path,
                    start,
                    passage.key
                ])?;
            }
            change.execute(
                "INSERT OR REPLACE INTO files(path, content) VALUES (?1, ?2)",
                [path, &content],
            )?;
        }
        change.commit()
    }

    /// The passages with every one of the words, the best first.
    pub fn search(&self, wanted: &Wanted<'_>) -> rusqlite::Result<Vec<Hit>> {
        let words: Vec<&str> = wanted.words.split_whitespace().collect();
        if words.is_empty() && wanted.by.is_none() {
            return Ok(Vec::new());
        }
        // The index knows runs of three letters; shorter words are looked for one by one.
        let (long, short): (Vec<&str>, Vec<&str>) =
            words.iter().partition(|word| word.chars().count() >= 3);
        let mut conditions = Vec::new();
        let mut values = Vec::new();
        if !long.is_empty() {
            conditions.push("passages MATCH ?".to_owned());
            let quoted: Vec<_> = long
                .iter()
                .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
                .collect();
            values.push(quoted.join(" "));
        }
        for word in &short {
            conditions.push("(title LIKE ? ESCAPE '\\' OR body LIKE ? ESCAPE '\\')".to_owned());
            let escaped = word
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_");
            values.extend([format!("%{escaped}%"), format!("%{escaped}%")]);
        }
        let kinds = vec!["?"; wanted.kinds.len()].join(", ");
        conditions.push(format!("kind IN ({kinds})"));
        values.extend(wanted.kinds.iter().map(|&kind| kind.to_owned()));
        if let Some(name) = wanted.by {
            conditions.push("title = ?".to_owned());
            values.push(name.to_owned());
        }
        let order = if long.is_empty() {
            "rowid"
        } else {
            "bm25(passages, 4.0, 1.0)"
        };
        let mut found = self.db.prepare(&format!(
            "SELECT kind, file, title, body, start, key FROM passages
             WHERE {} ORDER BY {order} LIMIT {}",
            conditions.join(" AND "),
            wanted.most
        ))?;
        let rows = found.query_map(params_from_iter(values), |row| {
            let body: String = row.get(3)?;
            let start: i64 = row.get(4)?;
            Ok(Hit {
                kind: row.get(0)?,
                file: row.get(1)?,
                title: row.get(2)?,
                excerpt: excerpt(&body, &words),
                start: usize::try_from(start).unwrap_or_default(),
                key: row.get(5)?,
            })
        })?;
        rows.collect()
    }
}

fn fingerprint(passages: &[Passage]) -> String {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    for passage in passages {
        (passage.kind, &passage.key, &passage.title).hash(&mut hasher);
        (&passage.body, passage.start).hash(&mut hasher);
    }
    format!("{}-{:016x}", passages.len(), hasher.finish())
}

/// The part of `body` around the first of `words`, in one line.
fn excerpt(body: &str, words: &[&str]) -> String {
    const BEFORE: usize = 32;
    const LENGTH: usize = 140;
    let letters: Vec<char> = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect();
    let lower: Vec<char> = letters
        .iter()
        .map(|c| c.to_lowercase().next().unwrap_or(*c))
        .collect();
    let first = words
        .iter()
        .filter_map(|word| {
            let word: Vec<char> = word.to_lowercase().chars().collect();
            lower.windows(word.len()).position(|part| part == word)
        })
        .min()
        .unwrap_or(0);
    let start = match letters.len() <= LENGTH {
        true => 0,
        false => first.saturating_sub(BEFORE),
    };
    let end = (start + LENGTH).min(letters.len());
    let middle: String = letters[start..end].iter().collect();
    let before = if start > 0 { "…" } else { "" };
    let after = if end < letters.len() { "…" } else { "" };
    format!("{before}{}{after}", middle.trim())
}

/// What there is to find, by file.
fn passages(project: &Project) -> BTreeMap<String, Vec<Passage>> {
    let mut files = BTreeMap::new();
    for scene in project.scenes() {
        let mut found = Vec::new();
        for part in scene.beats() {
            for beat in &part.beats {
                if !matches!(
                    beat.kind,
                    BeatKind::Dialogue | BeatKind::Narration | BeatKind::Choice
                ) {
                    continue;
                }
                let title = match beat.speaker.as_deref() {
                    Some(speaker) => project
                        .cast
                        .resolve(speaker)
                        .map_or(speaker, |character| &character.name),
                    None => "",
                };
                found.push(Passage {
                    kind: "line",
                    key: String::new(),
                    title: title.to_owned(),
                    body: beat.text.clone(),
                    start: beat.span.start,
                });
            }
        }
        files.insert(scene.file.clone(), found);
    }
    for character in project.cast.iter() {
        let expressions = character
            .expressions
            .iter()
            .map(|(key, source)| match source {
                ExpressionSource::Placeholder { placeholder } => format!("{key}: {placeholder}"),
                _ => key.clone(),
            });
        let expressions: Vec<_> = expressions.collect();
        let passage = Passage {
            kind: "character",
            key: character.id.clone(),
            title: character.name.clone(),
            body: format!(
                "{}\n{}\n{}",
                character.profile,
                character.aliases.join(", "),
                expressions.join("\n")
            ),
            start: 0,
        };
        files.insert(format!("characters/{}.yaml", character.id), vec![passage]);
    }
    for page in &project.lore {
        let words = [page.tags.join(" "), page.keywords.join(" ")].join(" ");
        let passage = Passage {
            kind: "lore",
            key: page.file.clone(),
            title: page.title.clone(),
            body: format!("{}\n{words}", page.body),
            start: 0,
        };
        files.insert(page.file.clone(), vec![passage]);
    }
    for entry in &project.glossary {
        let passage = Passage {
            kind: "glossary",
            key: entry.key.clone(),
            title: entry.title.clone(),
            body: entry.text.clone(),
            start: 0,
        };
        files.insert(entry.file.clone(), vec![passage]);
    }
    for made in project.translations() {
        let rows = project.text_rows(&made.language).into_iter();
        let texts = rows.filter(|row| !row.text.is_empty()).map(|row| Passage {
            kind: "text",
            title: row.speaker.unwrap_or_default(),
            body: row.text,
            start: 0,
            key: row.key,
        });
        files.insert(translation_file(&made.language), texts.collect());
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use kuroko_project::MemorySource;

    fn project(line: &str) -> Project {
        let source = MemorySource::new()
            .with("kuroko.json", r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#)
            .with("characters/rin.yaml", "id: rin\nname: Rin\nprofile: Sorts the mail.\n")
            .with("world/hill.md", "# Lantern Hill\n\n山の上の郵便局。 A 100% quiet place.\n")
            .with("glossary/post.md", "# Night post\n\nLetters nobody sent.\n")
            .with("scenes/a.scene.md", format!("## start | Closing\n\n**rin**: {line}\n"));
        Project::load(&source).expect("a game").project
    }

    fn search(index: &Index, words: &str, by: Option<&str>) -> Vec<Hit> {
        let kinds = &["line", "character", "lore", "glossary", "text"];
        let wanted = Wanted {
            words,
            kinds,
            by,
            most: 9,
        };
        index.search(&wanted).expect("searched")
    }

    fn kinds(index: &Index, words: &str) -> Vec<String> {
        let hits = search(index, words, None).into_iter();
        hits.map(|hit| hit.kind).collect()
    }

    #[test]
    fn words_are_found_everywhere() {
        let mut index = Index::in_memory().expect("an index");
        index
            .update(&project("The lantern is out."))
            .expect("indexed");
        let hits = search(&index, "LANTERN out", None);
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].title.as_str(), hits[0].start), ("Rin", 20));
        assert_eq!(kinds(&index, "lantern"), ["lore", "line"]);
        assert_eq!(kinds(&index, "mail"), ["character"]);
        assert_eq!(kinds(&index, "letters"), ["glossary"]);
        // What somebody says, and nothing of anybody else.
        assert_eq!(search(&index, "", Some("Rin")).len(), 2);
        assert_eq!(search(&index, "lantern", Some("Rin")).len(), 1);
        assert!(search(&index, "lantern", Some("Haru")).is_empty());
        // Two letters are a word in Japanese and Chinese.
        assert_eq!(kinds(&index, "郵便"), ["lore"]);
        assert_eq!(kinds(&index, "郵便局"), ["lore"]);
        assert_eq!(kinds(&index, "0%"), ["lore"]);
        assert!(kinds(&index, "_%").is_empty());
        assert!(kinds(&index, "\"x* OR").is_empty());
        assert!(kinds(&index, " ").is_empty());
    }

    #[test]
    fn the_index_follows_the_files() {
        let mut index = Index::in_memory().expect("an index");
        index.update(&project("Before.")).expect("indexed");
        index.update(&project("After.")).expect("indexed");
        assert!(kinds(&index, "before").is_empty());
        assert_eq!(kinds(&index, "after"), ["line"]);
    }

    #[test]
    fn a_long_text_is_cut_around_the_word() {
        let text = format!("{} needle {}", "hay ".repeat(60), "hay ".repeat(60));
        let cut = excerpt(&text, &["needle"]);
        assert!(cut.starts_with('…') && cut.ends_with('…') && cut.contains("needle"));
        assert!(cut.chars().count() < 145);
    }
}
