//! The tools that work on the game's folder, whether Studio is open or not.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

use anyhow::{Context as _, anyhow};
use kuroko_project::{
    AssetKind, BeatKind, CallSpec, DirSource, ExpressionSource, LoreEntry, Project, ProjectSource,
    Scene, SourceError,
};
use kuroko_tools::{
    Finding, Game, check, import,
    models::Models,
    report::{Check, Graph, Playtest, Playthrough},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::tool::{Answer, Tool};

/// The tools, in the order they are listed.
pub(crate) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "project_overview",
            "Overview of the game",
            "The game at a glance: its scenes with their labels, its characters with their \
             expressions, its variables, what `@call` may call, the collections those screens \
             show and their records, the directives of its own, the \
             pages of the lorebook, the entries of the glossary, and how many problems it has. \
             Start here.",
            overview,
        ),
        Tool::new(
            "lore_search",
            "Search the lorebook",
            "Finds what the lorebook (`world/*.md`) and the character cards say about something, \
             best matches first. Look facts up here before writing them into a scene.",
            lore,
        ),
        Tool::new(
            "story_graph",
            "Story graph",
            "How the story branches: every label as a node with its endings, whether it can be \
             reached, whether it is a dead end and whether the story comes back from a `@call` \
             of it, and every jump, choice, call and fall-through between them as an edge.",
            graph,
        ),
        Tool::new(
            "assets_unresolved",
            "Missing assets",
            "The pictures and sounds the story refers to and does not have, each with the \
             description the script gives of it, the files that would provide it, and where it \
             is used. The player shows placeholders for them meanwhile.",
            unresolved,
        ),
        Tool::new(
            "scene_read",
            "Read a scene",
            "A scene's script as it is on disk, with the line, kind, speaker and frozen id of \
             each beat, for `studio_jump_to` and for finding a place to edit.",
            read,
        ),
        Tool::new(
            "scene_validate",
            "Check a scene",
            "Checks a scene, or a new version of it before you write it, and says what is wrong \
             with file, line, column and a stable code. Without a scene, it checks the whole \
             game, its TSX screens included.",
            validate,
        ),
        Tool::new(
            "playtest_run",
            "Play the story",
            "Plays the story without a window. With a route, everything shown on that way; \
             without one, every way is tried: which endings can be reached, by which route, \
             results of calls and results of `@random`, what is never shown, and where the \
             story stops or loops.",
            playtest,
        ),
        Tool::new(
            "asset_register",
            "Add an asset",
            "Copies a picture, a sound, a font or an effect into the game under the key that \
             scripts and the theme use, so that it replaces the placeholder. A sprite also gets into \
             its character's card, and so does a model, whose key is the character. A file that was \
             there before is kept in `.cache/recovered`.",
            register,
        )
        .changing(),
    ]
}

/// No arguments.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Nothing {}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LoreSearch {
    /// Words to look for. Nothing lists every page.
    #[serde(default)]
    query: String,
    /// How many matches to give at most; 5 unless said.
    #[schemars(range(min = 1, max = 50))]
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Unresolved {
    /// Only assets of this kind.
    kind: Option<Kind>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SceneRead {
    /// The scene's id, such as `ch01_post_office`, or its file.
    scene: String,
    /// Only the part under this label.
    label: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct SceneValidate {
    /// The scene's id or its file; a new id is a scene still to be written.
    scene: Option<String>,
    /// The whole text the scene's file would have, to check it before it is
    /// written. Needs `scene`.
    source: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct PlaytestRun {
    /// The options to choose, from 0, one per menu. Every way is tried
    /// without it.
    route: Option<Vec<usize>>,
    /// What the calls on the route return, in turn, such as `[true, 3]`; those
    /// after it return their `mock_return`. Needs `route`.
    returns: Option<Vec<Value>>,
    /// What `@random` gives on the route, in turn, such as `[6, 1]`; those after
    /// it give the lowest they can. Needs `route`.
    rolls: Option<Vec<i64>>,
    /// What variables start as, by their names in scripts, such as
    /// `{ "affection.rin": 5 }`, instead of what `kuroko.json` says. Nothing
    /// is written.
    #[serde(default)]
    set: BTreeMap<String, Value>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AssetRegister {
    /// What the file is. A `mask` is a grayscale picture that a `rule`
    /// transition follows, `ui` is a picture for the theme's boxes or the
    /// icon, an `effect` is a WGSL shader for `@fx`.
    kind: Kind,
    /// The key scripts use, such as `post_office`. For a sprite it is
    /// `character/expression`, such as `rin/smile`, and so it is for a `face`
    /// that a card has a picture for; where a character has
    /// outfits or poses it is the file's place, such as
    /// `assets/chars/rin/uniform/smile.png`.
    key: String,
    /// The file to copy: an absolute path, or one relative to the game's
    /// folder.
    file: String,
}

/// A kind of asset.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Bg,
    Cg,
    Mask,
    Sprite,
    Face,
    Model,
    Prop,
    Bgm,
    Bgs,
    Se,
    Voice,
    Video,
    Font,
    Ui,
    Effect,
}

impl From<Kind> for AssetKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Bg => Self::Bg,
            Kind::Cg => Self::Cg,
            Kind::Mask => Self::Mask,
            Kind::Sprite => Self::Sprite,
            Kind::Face => Self::Face,
            Kind::Model => Self::Model,
            Kind::Prop => Self::Prop,
            Kind::Bgm => Self::Bgm,
            Kind::Bgs => Self::Bgs,
            Kind::Se => Self::Se,
            Kind::Voice => Self::Voice,
            Kind::Video => Self::Video,
            Kind::Font => Self::Font,
            Kind::Ui => Self::Ui,
            Kind::Effect => Self::Effect,
        }
    }
}

fn overview(dir: &Path, _: Nothing) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let project = game.project();
    let manifest = &project.manifest;
    let scenes: Vec<_> = project.scenes().map(outline).collect();
    let characters: Vec<_> = project
        .cast
        .iter()
        .map(|character| {
            let expressions: BTreeMap<_, _> = character
                .expressions
                .iter()
                .map(|(name, source)| (name, drawn(source)))
                .collect();
            json!({
                "id": character.id,
                "name": character.name,
                "aliases": character.aliases,
                "color": character.theme_color,
                "profile": character.profile,
                "outfits": character.outfits,
                "poses": character.poses,
                "expressions": expressions,
                "face": character.face,
                "model": character.model,
                "voiced": character.voiced,
            })
        })
        .collect();
    let world: Vec<_> = project
        .lore
        .iter()
        .map(|page| json!({ "file": page.file, "title": page.title, "tags": page.tags }))
        .collect();
    let glossary: Vec<_> = project
        .glossary
        .iter()
        .map(|entry| json!({ "key": entry.key, "file": entry.file, "title": entry.title }))
        .collect();
    let directives: BTreeMap<_, _> = project
        .shorthands
        .iter()
        .map(|(name, own)| {
            let about = json!({
                "description": own.description,
                "usage": own.usage(name),
                "do": own.lines,
                "fields": project.directive_fields.get(name),
            });
            (name, about)
        })
        .collect();
    let collections: BTreeMap<_, _> = project
        .collections
        .iter()
        .map(|(name, collection)| {
            let records = collection.records.iter();
            let records: Vec<_> = records
                .map(|record| {
                    let title = collection.title(record);
                    json!({ "id": record.id, "file": record.file, "title": title })
                })
                .collect();
            let about = json!({
                "declared_by": collection.call,
                "folder": format!("data/{name}/"),
                "definition": collection.spec,
                "records": records,
            });
            (name, about)
        })
        .collect();
    let calls: BTreeMap<&String, &CallSpec> = project.extensions.calls.iter().collect();
    let findings = game.findings();
    let errors = findings.iter().filter(|found| found.is_error()).count();
    Answer::new(&json!({
        "id": manifest.id,
        "title": manifest.title,
        "version": manifest.version,
        "entry": { "scene": manifest.entry_scene, "label": manifest.entry_label },
        "stage": { "width": manifest.stage.width, "height": manifest.stage.height },
        "locales": manifest.locales,
        "scenes": scenes,
        "characters": characters,
        "variables": manifest.variables,
        "persistent_variables": manifest.persistent_variables,
        "calls": calls,
        "collections": collections,
        "directives": directives,
        "world": world,
        "glossary": glossary,
        "health": {
            "errors": errors,
            "warnings": findings.len() - errors,
            "unresolved_assets": game.report.unresolved.len(),
        },
    }))
}

fn outline(scene: &Scene) -> Value {
    let labels: Vec<_> = scene
        .ast
        .labels
        .iter()
        .map(|label| {
            let beats = scene.label_beats(&label.id);
            json!({
                "id": label.id,
                "title": label.title,
                "line": scene.line_col(label.span.start).0,
                "beats": beats.map_or(0, |beats| beats.beats.len()),
            })
        })
        .collect();
    json!({
        "id": scene.id,
        "title": scene.title(),
        "file": scene.file,
        "labels": labels,
    })
}

/// The files of an expression, or what it should show.
fn drawn(source: &ExpressionSource) -> Value {
    match source {
        ExpressionSource::Image(file) => json!({ "files": [file] }),
        ExpressionSource::Layers { layers } => json!({ "layers": layers }),
        ExpressionSource::Card => json!({ "layers": "those of the card" }),
        ExpressionSource::Frames { frames, rate, once } => {
            json!({ "frames": frames, "rate": rate, "once": once })
        }
        ExpressionSource::Placeholder { placeholder } => json!({ "placeholder": placeholder }),
    }
}

/// The longest text of a page that is given whole, in characters.
const WHOLE: usize = 1500;

#[derive(Serialize)]
struct Hit {
    kind: &'static str,
    file: String,
    title: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>,
    text: String,
    /// Whether `text` leaves some of the page out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    excerpt: bool,
}

fn lore(dir: &Path, asked: LoreSearch) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let project = game.project();
    let words: Vec<String> = asked
        .query
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    let cards = project.cast.iter().map(|character| {
        let page = LoreEntry {
            file: format!("characters/{}.yaml", character.id),
            title: character.name.clone(),
            tags: Vec::new(),
            keywords: character.aliases.clone(),
            body: character.profile.clone(),
        };
        ("character", page)
    });
    let pages = project.lore.iter().map(|page| ("page", page.clone()));
    let mut found: Vec<_> = pages
        .chain(cards)
        .filter_map(|(kind, page)| Some((score(&page, &words)?, kind, page)))
        .collect();
    found.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
    let total = found.len();
    let shown = asked.limit.unwrap_or(5).clamp(1, 50);
    let hits: Vec<_> = found
        .into_iter()
        .take(if words.is_empty() { total } else { shown })
        .map(|(_, kind, page)| {
            let (text, excerpt) = passages(&page.body, &words);
            Hit {
                kind,
                file: page.file,
                title: page.title,
                tags: page.tags,
                text,
                excerpt,
            }
        })
        .collect();
    Answer::new(&json!({ "query": asked.query, "matches": total, "hits": hits }))
}

/// How well a page answers: how many of the words it has comes first, then
/// where. `None` when it has none.
fn score(page: &LoreEntry, words: &[String]) -> Option<(usize, usize)> {
    let title = page.title.to_lowercase();
    let body = page.body.to_lowercase();
    let topics = page.tags.iter().chain(&page.keywords);
    let topics: Vec<_> = topics.map(|topic| topic.to_lowercase()).collect();
    let of_word = |word: &String| {
        let in_topics = topics.iter().any(|topic| topic.contains(word.as_str()));
        8 * usize::from(title.contains(word.as_str()))
            + 6 * usize::from(in_topics)
            + body.matches(word.as_str()).count().min(5)
    };
    let scores: Vec<_> = words.iter().map(of_word).filter(|n| *n > 0).collect();
    (words.is_empty() || !scores.is_empty()).then(|| (scores.len(), scores.iter().sum()))
}

/// The body whole when it is short; else its paragraphs with the words, as
/// many as fit.
fn passages(body: &str, words: &[String]) -> (String, bool) {
    let body = body.trim();
    if body.chars().count() <= WHOLE {
        return (body.to_owned(), false);
    }
    let mut text = String::new();
    for paragraph in body.split("\n\n") {
        let lower = paragraph.to_lowercase();
        let wanted = words.is_empty() || words.iter().any(|word| lower.contains(word.as_str()));
        if !wanted {
            continue;
        }
        let left = WHOLE.saturating_sub(text.chars().count());
        if left == 0 {
            break;
        }
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        text.extend(paragraph.chars().take(left));
    }
    if text.is_empty() {
        text.extend(body.chars().take(WHOLE));
    }
    (text, true)
}

fn graph(dir: &Path, _: Nothing) -> anyhow::Result<Answer> {
    Answer::new(&Graph::of(&Game::open(dir)?))
}

fn unresolved(dir: &Path, asked: Unresolved) -> anyhow::Result<Answer> {
    let mut assets = Game::open(dir)?.report.unresolved;
    if let Some(kind) = asked.kind {
        assets.retain(|asset| asset.kind == kind.into());
    }
    Answer::new(&json!({ "count": assets.len(), "assets": assets }))
}

/// The scene with this id or file.
fn find<'a>(project: &'a Project, name: &str) -> anyhow::Result<&'a Scene> {
    let scene = project.scene(name).or_else(|| project.scene_in(name));
    scene.ok_or_else(|| {
        let known: Vec<_> = project.scenes().map(|scene| scene.id.as_str()).collect();
        anyhow!("there is no scene `{name}`: there are {}", known.join(", "))
    })
}

fn read(dir: &Path, asked: SceneRead) -> anyhow::Result<Answer> {
    #[derive(Serialize)]
    struct Beat<'a> {
        line: u32,
        kind: BeatKind,
        #[serde(skip_serializing_if = "Option::is_none")]
        speaker: &'a Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: &'a Option<String>,
    }
    let game = Game::open(dir)?;
    let scene = find(game.project(), &asked.scene)?;
    let mut span = 0..scene.source.len();
    if let Some(label) = &asked.label {
        let part = scene.label(label).ok_or_else(|| {
            let known: Vec<_> = scene.ast.labels.iter().map(|l| l.id.as_str()).collect();
            anyhow!(
                "`{}` has no label `{label}`: there are {}",
                scene.id,
                known.join(", ")
            )
        })?;
        let after = scene.ast.labels.iter().map(|label| label.span.start);
        let end = after.filter(|start| *start > part.span.start).min();
        span = part.span.start..end.unwrap_or(span.end);
    }
    let wanted = |id: &str| asked.label.as_deref().is_none_or(|label| label == id);
    let labels: Vec<_> = scene
        .ast
        .labels
        .iter()
        .filter(|label| wanted(&label.id))
        .map(|label| {
            let beats = scene.label_beats(&label.id);
            let beats = beats.map_or(&[][..], |beats| &beats.beats);
            let beats: Vec<_> = beats
                .iter()
                .map(|beat| Beat {
                    line: scene.line_col(beat.span.start).0,
                    kind: beat.kind,
                    speaker: &beat.speaker,
                    id: &beat.id,
                })
                .collect();
            json!({
                "id": label.id,
                "title": label.title,
                "line": scene.line_col(label.span.start).0,
                "beats": beats,
            })
        })
        .collect();
    Answer::new(&json!({
        "id": scene.id,
        "title": scene.title(),
        "file": scene.file,
        "first_line": scene.line_col(span.start).0,
        "source": &scene.source[span],
        "labels": labels,
    }))
}

/// A game with one file as it would be.
struct Edited<'a> {
    source: &'a DirSource,
    file: &'a str,
    text: &'a str,
}

impl ProjectSource for Edited<'_> {
    fn files(&self) -> Vec<String> {
        let mut files = self.source.files();
        if let Err(place) = files.binary_search_by(|file| file.as_str().cmp(self.file)) {
            files.insert(place, self.file.to_owned());
        }
        files
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        match path == self.file {
            true => Ok(self.text.to_owned()),
            false => self.source.read_text(path),
        }
    }
}

fn validate(dir: &Path, asked: SceneValidate) -> anyhow::Result<Answer> {
    let Some(name) = asked.scene else {
        anyhow::ensure!(asked.source.is_none(), "`source` needs a `scene`");
        return Answer::new(&Check::run(dir)?);
    };
    let game = Game::open(dir)?;
    let before = game.findings();
    let (file, found) = match &asked.source {
        None => (find(game.project(), &name)?.file.clone(), before.clone()),
        Some(text) => {
            let file = match find(game.project(), &name) {
                Ok(scene) => scene.file.clone(),
                Err(_) => new_file(&name)?,
            };
            let source = Edited {
                source: &game.source,
                file: &file,
                text,
            };
            let report = check(&Project::load(&source)?, &mut Models::new(dir));
            let found = report.diagnostics.iter().map(Finding::from).collect();
            (file, found)
        }
    };
    let (here, elsewhere): (Vec<Finding>, Vec<_>) =
        found.into_iter().partition(|found| found.file == file);
    // What was wrong anyway is not this scene's doing.
    let known: BTreeSet<_> = before
        .iter()
        .map(|found| (&found.file, &found.code, &found.message))
        .collect();
    let elsewhere: Vec<_> = elsewhere
        .into_iter()
        .filter(|found| !known.contains(&(&found.file, &found.code, &found.message)))
        .collect();
    let errors = here.iter().chain(&elsewhere).filter(|f| f.is_error());
    let errors = errors.count();
    Answer::new(&json!({
        "ok": errors == 0,
        "file": file,
        "errors": errors,
        "warnings": here.len() + elsewhere.len() - errors,
        "diagnostics": here,
        "new_elsewhere": elsewhere,
    }))
}

/// The file of a scene that does not exist yet.
fn new_file(name: &str) -> anyhow::Result<String> {
    const SUFFIX: &str = ".scene.md";
    let id = name.strip_prefix("scenes/").unwrap_or(name);
    let id = id.strip_suffix(SUFFIX).unwrap_or(id);
    anyhow::ensure!(
        !id.is_empty() && !id.contains(['/', '\\', ':', '.']),
        "`{name}` cannot be the id of a scene"
    );
    Ok(format!("scenes/{id}{SUFFIX}"))
}

fn playtest(dir: &Path, asked: PlaytestRun) -> anyhow::Result<Answer> {
    let returns = asked.returns.unwrap_or_default();
    let rolls = asked.rolls.unwrap_or_default();
    anyhow::ensure!(
        asked.route.is_some() || (returns.is_empty() && rolls.is_empty()),
        "`returns` and `rolls` go with a `route`"
    );
    let how = Playthrough {
        route: asked.route,
        returns,
        rolls,
        set: asked.set,
    };
    Answer::new(&Playtest::run(Game::open(dir)?, how)?)
}

fn register(dir: &Path, asked: AssetRegister) -> anyhow::Result<Answer> {
    let game = Game::open(dir)?;
    let from: PathBuf = dir.join(&asked.file);
    let kind = AssetKind::from(asked.kind);
    let changed = import::register(dir, game.project(), kind, &asked.key, &from)?;
    let now = Game::open(dir).context("the file is in the game now")?;
    let missing = now.report.unresolved;
    let found = !missing
        .iter()
        .any(|asset| asset.kind == kind && asset.key == asked.key);
    Answer::new(&json!({
        "changed": changed,
        "resolved": found,
        "unresolved_assets": missing.len(),
    }))
}
