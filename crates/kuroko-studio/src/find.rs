//! Finding anything of a game from one place: what it has by its names, where
//! those are used, and what is written in it.
//!
//! `@` in front of a query looks for people and what they say, `#` for the
//! parts of the story.

use std::cmp::Reverse;

use kuroko_project::{AssetKind, AssetUse, CheckReport, Project};
use kuroko_script::Value;
use serde::Serialize;

use crate::{
    records,
    search::{Hit, Index, Wanted},
    snapshot,
    text::Position,
    uses,
    workspace::Workspace,
};

/// What was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Scene,
    Label,
    Character,
    /// Somebody as they look with an expression.
    Expression,
    Asset,
    Animation,
    Variable,
    /// Content of the game's own screens.
    Record,
    /// A line that comes to the only thing that is called like that.
    Use,
    Line,
    Lore,
    Glossary,
    /// A translated text.
    Text,
}

/// Something of the game, and where it is.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct Found {
    kind: Kind,
    /// What the script calls it; for a use what it comes to, and for a
    /// translated text what that is known by.
    key: String,
    /// What it is called, or who says it.
    title: String,
    /// The text around what was looked for.
    excerpt: String,
    file: Option<String>,
    at: Position,
    /// What a file is to the script.
    #[serde(skip_serializing_if = "Option::is_none")]
    asset: Option<AssetKind>,
    /// How many places come to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    uses: Option<usize>,
    /// The language of a translated text.
    #[serde(skip_serializing_if = "Option::is_none")]
    language: Option<String>,
}

/// How many are found by name, of each kind.
const NAMED: usize = 20;
/// How many places of one thing there are, how many lines, and other texts.
const USES: usize = 40;
const LINES: usize = 60;
const OTHERS: usize = 20;

/// A name as it is looked for: `mast_night` and `Mast night` are one.
fn plain(name: &str) -> String {
    let words = name.split(|c: char| c.is_whitespace() || matches!(c, '_' | '-' | '/' | '.'));
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ").to_lowercase()
}

/// How well one of `names` is what `wanted` says, the best first; `None` where
/// it is not.
fn rank(wanted: &str, names: &[&str]) -> Option<u8> {
    if wanted.is_empty() {
        return Some(4);
    }
    let names: Vec<_> = names.iter().map(|name| plain(name)).collect();
    let best = names.iter().filter_map(|name| {
        let at = name.find(wanted)?;
        Some(match (name == wanted, at) {
            (true, _) => 0,
            (false, 0) => 1,
            (false, _) if name[..at].ends_with(' ') => 2,
            _ => 3,
        })
    });
    let all = names.join(" ");
    let every = || wanted.split(' ').all(|word| all.contains(word));
    best.min().or_else(|| every().then_some(4))
}

/// What is called like that, the best first and else in the order it comes in.
struct Names<'a> {
    wanted: &'a str,
    found: Vec<(u8, Found)>,
}

impl Names<'_> {
    fn look(&mut self, names: &[&str], found: impl FnOnce() -> Found) {
        if let Some(rank) = rank(self.wanted, names) {
            self.found.push((rank, found()));
        }
    }

    fn take(&mut self) -> Vec<(u8, Found)> {
        self.found.sort_by_key(|(rank, _)| *rank);
        self.found.truncate(NAMED);
        std::mem::take(&mut self.found)
    }
}

fn found(kind: Kind, key: &str, title: &str) -> Found {
    Found {
        kind,
        key: key.to_owned(),
        title: title.to_owned(),
        excerpt: String::new(),
        file: None,
        at: Position::default(),
        asset: None,
        uses: None,
        language: None,
    }
}

/// The scenes and their parts.
fn story(project: &Project, wanted: &str) -> Vec<(u8, Found)> {
    let mut names = Names {
        wanted,
        found: Vec::new(),
    };
    for scene in project.scenes() {
        names.look(&[&scene.id, scene.title()], || Found {
            file: Some(scene.file.clone()),
            ..found(Kind::Scene, &scene.id, scene.title())
        });
    }
    let mut all = names.take();
    for scene in project.scenes() {
        for label in &scene.ast.labels {
            let title = label.title.as_deref().unwrap_or(&label.id);
            names.look(&[&label.id, title], || Found {
                excerpt: scene.title().to_owned(),
                file: Some(scene.file.clone()),
                at: Position::of(&scene.source, label.span.start),
                ..found(Kind::Label, &label.id, title)
            });
        }
    }
    all.append(&mut names.take());
    all
}

/// Somebody of the cast; and with `faces` how they look.
fn cast(project: &Project, wanted: &str, faces: bool) -> Vec<(u8, Found)> {
    let mut names = Names {
        wanted,
        found: Vec::new(),
    };
    let file = |id: &str| Some(format!("characters/{id}.yaml"));
    for character in project.cast.iter() {
        let mut called = vec![character.id.as_str(), &character.name];
        called.extend(character.aliases.iter().map(String::as_str));
        names.look(&called, || Found {
            excerpt: character
                .profile
                .lines()
                .next()
                .unwrap_or_default()
                .to_owned(),
            file: file(&character.id),
            ..found(Kind::Character, &character.id, &character.name)
        });
    }
    let mut all = names.take();
    if faces && !wanted.is_empty() {
        for character in project.cast.iter() {
            for expression in character.expressions.keys() {
                let called = format!("{} {expression}", character.name);
                let known = format!("{} {expression}", character.id);
                names.look(&[&called, &known], || Found {
                    file: file(&character.id),
                    asset: Some(AssetKind::Sprite),
                    ..found(
                        Kind::Expression,
                        &format!("{}/{expression}", character.id),
                        &called,
                    )
                });
            }
        }
        // All of somebody's are no answer to their name.
        all.extend(
            names
                .take()
                .into_iter()
                .filter(|(rank, _)| *rank == 0 || *rank == 3),
        );
    }
    all
}

/// The files, those that are still to be made among them.
fn assets(project: &Project, report: &CheckReport, wanted: &str) -> Vec<(u8, Found)> {
    let mut names = Names {
        wanted,
        found: Vec::new(),
    };
    for file in project.asset_files() {
        let Some((kind, key)) = snapshot::called(file) else {
            continue;
        };
        // They are drawn with a card, and found with it.
        if matches!(kind, AssetKind::Sprite | AssetKind::Face) {
            continue;
        }
        names.look(&[&key], || Found {
            file: Some(file.to_owned()),
            asset: Some(kind),
            uses: Some(report.places.get(file).map_or(0, Vec::len)),
            ..found(Kind::Asset, &key, &key)
        });
    }
    for missing in &report.unresolved {
        if matches!(missing.kind, AssetKind::Sprite | AssetKind::Face) {
            continue;
        }
        let description = missing.description.as_deref().unwrap_or_default();
        names.look(&[&missing.key, description], || Found {
            excerpt: description.to_owned(),
            asset: Some(missing.kind),
            uses: Some(missing.refs.len()),
            ..found(Kind::Asset, &missing.key, &missing.key)
        });
    }
    names.take()
}

fn values(project: &Project, report: &CheckReport, wanted: &str) -> Vec<(u8, Found)> {
    let mut names = Names {
        wanted,
        found: Vec::new(),
    };
    for name in project.animations().keys() {
        names.look(&[name], || found(Kind::Animation, name, name));
    }
    let mut all = names.take();
    let manifest = &project.manifest;
    let kept = manifest.persistent_variables.keys();
    let kept = kept.map(|name| format!("persistent.{name}"));
    for path in manifest.variables.keys().cloned().chain(kept) {
        let uses = report.variables.get(&path).map_or(0, Vec::len);
        names.look(&[&path], || Found {
            uses: Some(uses),
            ..found(Kind::Variable, &path, &path)
        });
    }
    all.append(&mut names.take());
    all.append(&mut records(project, report, wanted));
    all
}

/// The records of the collections, by their ids, their titles and what else
/// they say to players.
fn records(project: &Project, report: &CheckReport, wanted: &str) -> Vec<(u8, Found)> {
    let mut names = Names {
        wanted,
        found: Vec::new(),
    };
    for (name, collection) in &project.collections {
        let uses = report.records.get(name);
        for record in &collection.records {
            let title = collection.title(record);
            let fields = collection.spec.fields.iter();
            let said = fields.filter(|(_, field)| field.localized);
            let said = said.filter_map(|(field, _)| match record.values.get(field)? {
                Value::String(text) => Some(text.as_str()),
                _ => None,
            });
            let said: Vec<&str> = said.filter(|text| *text != title).collect();
            let called: Vec<&str> = [record.id.as_str(), title]
                .into_iter()
                .chain(said.iter().copied())
                .collect();
            let holds = |text: &&&str| !wanted.is_empty() && plain(text).contains(wanted);
            let titled = holds(&&title) || holds(&&record.id.as_str());
            let words = said.iter().find(holds).filter(|_| !titled);
            names.look(&called, || Found {
                excerpt: match words {
                    Some(words) => (*words).to_owned(),
                    None => collection.spec.name.clone().unwrap_or(name.clone()),
                },
                file: Some(record.file.clone()),
                uses: Some(uses.map_or(0, |uses| uses.named.get(&record.id).map_or(0, Vec::len))),
                ..found(Kind::Record, &format!("{name}/{}", record.id), title)
            });
        }
    }
    names.take()
}

/// The lines that come to `thing`.
fn places(workspace: &Workspace, thing: &Found) -> Vec<Found> {
    let place = |file: &str, line: u32, words: String| Found {
        excerpt: words,
        file: Some(file.to_owned()),
        at: Position {
            line: line as usize,
            column: 0,
        },
        asset: thing.asset,
        ..found(Kind::Use, &thing.key, scene_title(workspace, file))
    };
    let mut all: Vec<Found> = match (thing.kind, thing.asset) {
        (Kind::Asset | Kind::Expression, Some(kind)) => uses::of(workspace, kind, &thing.key)
            .places()
            .filter_map(|(file, line, words)| Some(place(file?, line, words.to_owned())))
            .collect(),
        (Kind::Variable, _) => {
            let places = workspace.report().variables.get(&thing.key);
            let words = |at: &AssetUse| {
                let text = workspace.text(&at.file).unwrap_or_default();
                let line = text.lines().nth((at.line as usize).saturating_sub(1));
                line.unwrap_or_default().trim().to_owned()
            };
            places
                .into_iter()
                .flatten()
                .map(|at| place(&at.file, at.line.saturating_sub(1), words(at)))
                .collect()
        }
        (Kind::Record, _) => {
            let (collection, id) = thing.key.split_once('/').unwrap_or_default();
            let uses = records::of(workspace, collection, id).places.into_iter();
            uses.map(|at| place(&at.file, at.line, at.words)).collect()
        }
        _ => Vec::new(),
    };
    all.truncate(USES);
    all
}

fn scene_title<'a>(workspace: &'a Workspace, file: &'a str) -> &'a str {
    let mut scenes = workspace.project().scenes();
    scenes
        .find(|scene| scene.file == file)
        .map_or(file, |scene| scene.title())
}

/// What `query` finds, by kind.
pub(crate) fn find(
    workspace: &Workspace,
    index: &Index,
    query: &str,
) -> rusqlite::Result<Vec<Found>> {
    let (project, report) = (workspace.project(), workspace.report());
    let query = query.trim();
    if let Some(name) = query.strip_prefix('#') {
        return Ok(bare(story(project, &plain(name))));
    }
    if let Some(name) = query.strip_prefix('@') {
        return people(workspace, index, &plain(name));
    }
    let wanted = plain(query);
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let mut named = story(project, &wanted);
    named.extend(cast(project, &wanted, true));
    named.extend(assets(project, report, &wanted));
    named.extend(values(project, report, &wanted));
    let used = |(_, thing): &&(u8, Found)| thing.uses.is_some() || thing.kind == Kind::Expression;
    // Where it is used is asked of one thing, and not of a list of them.
    let exact: Vec<_> = named
        .iter()
        .filter(used)
        .filter(|(rank, _)| *rank == 0)
        .collect();
    let asked = match (exact.as_slice(), named.iter().filter(used).count()) {
        ([(_, thing)], _) => Some(thing),
        ([], 1) => named.iter().find(used).map(|(_, thing)| thing),
        _ => None,
    };
    let places = asked.map_or_else(Vec::new, |thing| places(workspace, thing));
    let mut all = bare(named);
    all.extend(places);
    let by_name = all.iter().any(|found| found.kind == Kind::Character);
    for (kinds, most) in [
        (&["line"][..], LINES),
        (&["character", "lore", "glossary"], OTHERS),
        (&["text"], OTHERS),
    ] {
        let hits = index.search(&Wanted {
            words: query,
            kinds,
            by: None,
            most,
        })?;
        for hit in hits {
            let hit = passage(workspace, hit);
            // Somebody is there already by their name.
            if !all.iter().any(|other| {
                hit.kind == Kind::Character && other.kind == hit.kind && other.key == hit.key
            }) {
                all.push(hit);
            }
        }
    }
    // Who is found by what is written about them goes with those who have the
    // name; where nobody has it, the lines come first.
    all.sort_by_key(|found| match found.kind {
        Kind::Character if !by_name => (Kind::Line as u8, 1),
        kind => (kind as u8, 0),
    });
    Ok(all)
}

/// Somebody, and what they say. After their name are words of that.
fn people(workspace: &Workspace, index: &Index, wanted: &str) -> rusqlite::Result<Vec<Found>> {
    let project = workspace.project();
    let named = cast(project, wanted, true);
    if wanted.is_empty() || !named.is_empty() {
        let lines = match named.as_slice() {
            [(_, one), ..] if !wanted.is_empty() && one.kind == Kind::Character => {
                said(workspace, index, &one.title, "")?
            }
            _ => Vec::new(),
        };
        let mut all = bare(named);
        all.extend(lines);
        return Ok(all);
    }
    // The longest name that the query starts with.
    let called = |character: &kuroko_project::Character| {
        let names = [&character.id, &character.name];
        let names = names
            .into_iter()
            .chain(&character.aliases)
            .map(|name| plain(name));
        let fits = names.filter(|name| wanted.starts_with(&format!("{name} ")));
        fits.map(|name| name.len()).max()
    };
    let who = project
        .cast
        .iter()
        .filter_map(|one| Some((called(one)?, one)));
    let Some((name, who)) = who.max_by_key(|(name, one)| (*name, Reverse(&one.id))) else {
        return Ok(Vec::new());
    };
    said(workspace, index, &who.name, &wanted[name..])
}

fn said(
    workspace: &Workspace,
    index: &Index,
    name: &str,
    words: &str,
) -> rusqlite::Result<Vec<Found>> {
    let hits = index.search(&Wanted {
        words,
        kinds: &["line"],
        by: Some(name),
        most: LINES,
    })?;
    Ok(hits
        .into_iter()
        .map(|hit| passage(workspace, hit))
        .collect())
}

fn passage(workspace: &Workspace, hit: Hit) -> Found {
    let kind = match hit.kind.as_str() {
        "character" => Kind::Character,
        "lore" => Kind::Lore,
        "glossary" => Kind::Glossary,
        "text" => Kind::Text,
        _ => Kind::Line,
    };
    let text = workspace.text(&hit.file).unwrap_or_default();
    let language = hit.file.strip_prefix("locales/");
    let language = language.and_then(|file| file.strip_suffix(".json"));
    Found {
        kind,
        excerpt: hit.excerpt,
        at: Position::of(text, hit.start),
        language: language.filter(|_| kind == Kind::Text).map(str::to_owned),
        file: Some(hit.file),
        ..found(kind, &hit.key, &hit.title)
    }
}

fn bare(ranked: Vec<(u8, Found)>) -> Vec<Found> {
    ranked.into_iter().map(|(_, found)| found).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::Folder;

    fn game() -> (Folder, Workspace, Index) {
        let folder = Folder::new("find");
        folder.write(
            "kuroko.json",
            r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
                 "variables": { "night_count": { "type": "int", "default": 0 } },
                 "locales": { "default": "en", "supported": ["en", "ja"] } }"#,
        );
        folder.write("characters/sena.yaml", "id: sena\nname: Sena\naliases: [Operator]\nprofile: Reads the news at night.\nexpressions:\n  normal: ~\n  tired: ~\n");
        folder.write("characters/iwao.yaml", "id: iwao\nname: Iwao\n");
        folder.write("assets/bg/mast_night.png", "");
        folder.write("assets/bg/mast_day.png", "");
        folder.write("animations/night_walk.yaml", "duration: 0.5\ntracks:\n  y:\n    - { at: 0, value: 0 }\n    - { at: 1, value: 0.1 }\n");
        folder.write(
            "scenes/a.scene.md",
            "## start | The mast\n\n@bg mast_night\n\n<!-- @id a_1 -->\n**Sena**: The night is long.\n\n@set night_count += 1\n\n**Iwao**: The mast stands.\n\n## last_mast\n\n@bg mast_night\n\n@ending end\n",
        );
        folder.write(
            "locales/ja.json",
            r#"{ "schema_version": 1, "language": "ja", "beats": { "a_1": { "source": "The night is long.", "text": "夜は長い。" } } }"#,
        );
        let workspace = Workspace::open(&folder.0).expect("a game");
        let mut index = Index::in_memory().expect("an index");
        index.update(workspace.project()).expect("indexed");
        (folder, workspace, index)
    }

    fn told(all: &[Found]) -> Vec<String> {
        let told = all.iter().map(|found| {
            let kind = serde_json::to_value(found.kind).expect("a kind");
            format!("{} {}", kind.as_str().unwrap_or_default(), found.key)
        });
        told.collect()
    }

    #[test]
    fn everything_is_found_by_its_names_and_its_words() {
        let (_folder, workspace, index) = game();
        let find = |query: &str| find(&workspace, &index, query).expect("searched");
        for query in ["mast_night", "mast night"] {
            let all = find(query);
            assert_eq!(
                told(&all)[..3],
                ["asset mast_night", "use mast_night", "use mast_night"]
            );
            assert_eq!(all[0].uses, Some(2));
            assert_eq!((all[1].at.line, all[2].at.line), (2, 13));
            assert_eq!(all[1].excerpt, "@bg mast_night");
        }
        // Every kind, and no places where there is more than one thing.
        assert_eq!(
            told(&find("night")),
            [
                "asset mast_night",
                "animation night_walk",
                "variable night_count",
                "line ",
                "character sena"
            ]
        );
        let night = find("night_count");
        assert_eq!(told(&night), ["variable night_count", "use night_count"]);
        assert_eq!(night[1].at.line, 7);
        let made = find("長い");
        assert_eq!(told(&made), ["text beat:a_1"]);
        assert_eq!(made[0].language.as_deref(), Some("ja"));
        assert!(find(" ").is_empty());
    }

    #[test]
    fn a_sign_says_what_is_meant() {
        let (_folder, workspace, index) = game();
        let find = |query: &str| told(&find(&workspace, &index, query).expect("searched"));
        assert_eq!(find("#"), ["scene a", "label start", "label last_mast"]);
        assert_eq!(find("#mast"), ["label start", "label last_mast"]);
        assert_eq!(find("@"), ["character iwao", "character sena"]);
        assert_eq!(find("@operator"), ["character sena", "line "]);
        assert_eq!(find("@Sena long"), ["line "]);
        assert!(find("@Sena stands").is_empty());
        assert_eq!(find("@sena tired"), ["expression sena/tired"]);
    }

    #[test]
    fn a_name_is_found_as_it_is_written_and_as_it_is_read() {
        for query in ["mast_night", "mast night", "Mast Night"] {
            assert_eq!(rank(&plain(query), &["mast_night"]), Some(0));
        }
        assert_eq!(rank("mast", &["mast_night"]), Some(1));
        assert_eq!(rank("night", &["mast_night"]), Some(2));
        assert_eq!(rank("ight", &["mast_night"]), Some(3));
        assert_eq!(rank("night mast", &["mast_night"]), Some(4));
        assert_eq!(rank("night sea", &["mast_night"]), None);
        assert_eq!(rank("局", &["post", "山の郵便局"]), Some(3));
    }
}
