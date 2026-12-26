//! Everything the Studio's panels show about a game, as one JSON value. The
//! TypeScript types are in `packages/kuroko-studio-ui/src/native/types.ts`.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use kuroko_project::{
    ArgSpec, AssetKind, AssetUse, CallKind, CallSpec, Character, Collection, CollectionUses,
    Display, Dress, FieldHint, FileUse, Keyframes, LoreEntry, Manifest, Node, Offset, Project,
    Record, RecordField, ResolvedTheme, Theme, UnresolvedAsset,
};
use kuroko_script::{Diagnostic, Shorthand, Shorthands, Value, ValueType};
use serde::{Deserialize, Serialize};

use crate::{
    complete,
    text::{Lines, Position, Range},
    uses,
    workspace::Workspace,
};

/// A game at one moment.
#[derive(Serialize)]
pub struct Snapshot<'a> {
    folder: String,
    /// Why the files as they are now are no game; the rest is then from before.
    broken: Option<&'a str>,
    manifest: &'a Manifest,
    theme: &'a Theme,
    look: ResolvedTheme,
    characters: Vec<Card<'a>>,
    scenes: Vec<SceneInfo<'a>>,
    lore: Vec<Page<'a>>,
    glossary: Vec<Entry<'a>>,
    directives: Vec<OwnDirective>,
    calls: Vec<OwnCall<'a>>,
    /// The content of the game's own screens.
    collections: Vec<OwnCollection<'a>>,
    /// How the game's people, props and camera move by themselves, by name.
    animations: &'a BTreeMap<String, Keyframes>,
    assets: Vec<AssetFile<'a>>,
    /// Where the pictures that were replaced are read from.
    copies: &'a BTreeMap<String, String>,
    unresolved: Vec<Missing<'a>>,
    problems: Vec<Problem<'a>>,
    unsaved: Vec<&'a str>,
    conflicts: Vec<&'a str>,
    /// The lines of the scenes that have to do with each variable.
    uses: BTreeMap<&'a str, Vec<Use<'a>>>,
    custom_ui: bool,
    /// The files of `ui/` that take the place of a part of the player, by what
    /// the player calls it.
    ui_parts: BTreeMap<&'static str, &'static str>,
}

#[derive(Serialize)]
struct Use<'a> {
    file: &'a str,
    line: usize,
}

#[derive(Serialize)]
struct Card<'a> {
    #[serde(flatten)]
    character: &'a Character,
    file: String,
    sprites: BTreeMap<&'a str, SpriteFiles>,
}

/// What an expression is drawn with.
#[derive(Serialize)]
pub struct SpriteFiles {
    layers: Vec<String>,
    offsets: Vec<Offset>,
    missing: Vec<String>,
    description: Option<String>,
}

#[derive(Serialize)]
struct SceneInfo<'a> {
    id: &'a str,
    title: &'a str,
    file: &'a str,
    entry: bool,
    beats: usize,
    labels: Vec<LabelInfo<'a>>,
}

#[derive(Serialize)]
struct LabelInfo<'a> {
    id: &'a str,
    title: Option<&'a str>,
    /// From 0.
    line: usize,
    beats: usize,
    endings: Vec<&'a str>,
    reachable: bool,
    dead_end: bool,
}

#[derive(Serialize)]
struct Page<'a> {
    file: &'a str,
    title: &'a str,
    tags: &'a [String],
    /// How it begins, below its title.
    excerpt: String,
}

/// An entry of the glossary.
#[derive(Serialize)]
struct Entry<'a> {
    key: &'a str,
    file: &'a str,
    title: &'a str,
    excerpt: String,
}

/// A directive of the project's own. What reads and writes scenes takes them
/// too, so that it works for every game alike.
#[derive(Serialize, Deserialize)]
pub struct OwnDirective {
    name: String,
    description: String,
    /// What each parameter is where a script leaves it out; `None` for one that
    /// has to be given.
    params: BTreeMap<String, Option<String>>,
    lines: Vec<String>,
    /// One use of it.
    example: String,
    /// How its parameters are asked for, in the order that is said. The
    /// scripts are read without it.
    #[serde(skip_deserializing)]
    fields: Vec<(String, FieldHint)>,
}

/// What a `@call` of the game's own TSX takes and gives.
#[derive(Serialize)]
struct OwnCall<'a> {
    target: &'a str,
    kind: CallKind,
    name: Option<&'a str>,
    description: Option<&'a str>,
    /// The module, project-relative.
    module: String,
    /// The file that declares it.
    declared: &'a str,
    args: Vec<OwnArg<'a>>,
    returns: Option<ValueType>,
    /// The collections that its screen shows.
    reads: Vec<&'a str>,
    /// What a playtest lets it return, the usual first, by the names it has.
    results: Vec<OwnResult<'a>>,
}

/// One argument of a call, in the order they are declared.
#[derive(Serialize)]
struct OwnArg<'a> {
    name: &'a str,
    #[serde(flatten)]
    spec: &'a ArgSpec,
}

/// A collection with its records, in their order.
#[derive(Serialize)]
struct OwnCollection<'a> {
    name: &'a str,
    title: Option<&'a str>,
    description: Option<&'a str>,
    /// The call that declares it.
    call: &'a str,
    /// The file that does.
    declared: &'a str,
    display: &'a Display,
    fields: Vec<OwnField<'a>>,
    records: Vec<OwnRecord<'a>>,
    /// The files that cannot be read.
    damaged: &'a [String],
}

#[derive(Serialize)]
struct OwnField<'a> {
    name: &'a str,
    #[serde(flatten)]
    spec: &'a RecordField,
}

#[derive(Serialize)]
struct OwnRecord<'a> {
    #[serde(flatten)]
    record: &'a Record,
    /// What people know it by.
    title: &'a str,
    /// How many places name it.
    uses: usize,
}

impl<'a> OwnCollection<'a> {
    fn new(name: &'a str, collection: &'a Collection, uses: Option<&CollectionUses>) -> Self {
        let Collection { spec, .. } = collection;
        let named = |id: &str| uses.and_then(|uses| uses.named.get(id));
        let records = collection.records.iter();
        let fields = spec.fields.iter();
        Self {
            name,
            title: spec.name.as_deref(),
            description: spec.description.as_deref(),
            call: &collection.call,
            declared: &collection.declared,
            display: &spec.display,
            fields: fields.map(|(name, spec)| OwnField { name, spec }).collect(),
            records: records
                .map(|record| OwnRecord {
                    title: collection.title(record),
                    uses: named(&record.id).map_or(0, Vec::len),
                    record,
                })
                .collect(),
            damaged: &collection.damaged,
        }
    }
}

#[derive(Serialize)]
struct OwnResult<'a> {
    value: Value,
    name: Option<&'a str>,
}

impl<'a> OwnCall<'a> {
    fn new(target: &'a str, spec: &'a CallSpec) -> Self {
        let args = spec.args_schema.iter();
        let name = |value: &Value| {
            let named = spec.results.iter().find(|result| result.value == *value);
            named.map(|result| result.name.as_str())
        };
        let results = spec.mock_returns().into_iter();
        Self {
            target,
            kind: spec.kind,
            name: spec.name.as_deref(),
            description: spec.description.as_deref(),
            module: spec.module_path(),
            declared: spec.component.as_deref().unwrap_or("ui/extensions.json"),
            args: args.map(|(name, spec)| OwnArg { name, spec }).collect(),
            reads: spec.reads().into_iter().collect(),
            returns: spec.returns_schema.as_ref().map(|schema| schema.value_type),
            results: results
                .map(|value| OwnResult {
                    name: name(&value),
                    value,
                })
                .collect(),
        }
    }
}

impl OwnDirective {
    fn new(name: &str, own: &Shorthand, fields: Option<&IndexMap<String, FieldHint>>) -> Self {
        let fields = fields.into_iter().flatten();
        Self {
            fields: fields
                .map(|(param, hint)| (param.clone(), hint.clone()))
                .collect(),
            name: name.to_owned(),
            description: own.description.clone(),
            params: own.params.clone(),
            lines: own.lines.clone(),
            example: complete::example(name, own),
        }
    }
}

/// The directives of a project, as [`Snapshot`] has them, for reading scenes.
pub fn shorthands(own: Vec<OwnDirective>) -> Shorthands {
    let mut known = Shorthands::default();
    for own in own {
        let shorthand = Shorthand {
            description: own.description,
            params: own.params,
            lines: own.lines,
        };
        known.insert(own.name, shorthand);
    }
    known
}

#[derive(Serialize)]
struct AssetFile<'a> {
    file: &'a str,
    /// `None` for what is in no folder scripts look in.
    kind: Option<AssetKind>,
    key: String,
    /// How often each file of the game comes to it. The player itself is ``.
    uses: BTreeMap<&'a str, usize>,
}

/// An asset that is still to be made.
#[derive(Serialize)]
struct Missing<'a> {
    kind: AssetKind,
    key: &'a str,
    description: Option<&'a str>,
    expected: &'a [String],
    /// How often it is used.
    uses: usize,
    /// The same, by the files that ask for it.
    places: BTreeMap<&'a str, usize>,
    /// Where it is used first, the line from 0.
    file: Option<&'a str>,
    line: usize,
}

/// A finding with its place as the editors count.
#[derive(Serialize)]
struct Problem<'a> {
    code: &'static str,
    severity: kuroko_script::Severity,
    message: &'a str,
    help: Option<&'a str>,
    file: &'a str,
    range: Range,
}

/// The state of `workspace`.
pub fn of(workspace: &Workspace) -> Snapshot<'_> {
    let project = workspace.project();
    let report = workspace.report();
    let characters = project.cast.iter().map(|character| {
        let sprites = character.expressions.keys().filter_map(|key| {
            let files = sprite(project, &character.id, key, Dress::default())?;
            Some((key.as_str(), files))
        });
        Card {
            character,
            file: format!("characters/{}.yaml", character.id),
            sprites: sprites.collect(),
        }
    });
    let scenes = project.scenes().map(|scene| {
        let nodes = report.graph.nodes.iter();
        let labels: Vec<_> = nodes
            .filter(|node| node.id.scene == scene.id)
            .map(label)
            .collect();
        SceneInfo {
            id: &scene.id,
            title: scene.title(),
            file: &scene.file,
            entry: scene.id == project.manifest.entry_scene,
            beats: labels.iter().map(|label| label.beats).sum(),
            labels,
        }
    });
    let lore = project.lore.iter().map(|page: &LoreEntry| Page {
        file: &page.file,
        title: &page.title,
        tags: &page.tags,
        excerpt: excerpt(&page.body),
    });
    let glossary = project.glossary.iter().map(|entry| Entry {
        key: &entry.key,
        file: &entry.file,
        title: &entry.title,
        excerpt: excerpt(&entry.text),
    });
    let own = project.shorthands.iter();
    let broken = workspace.broken();
    let broken_at = broken.and_then(|broken| broken.diagnostic.as_ref());
    Snapshot {
        folder: kuroko_tools::files::slashes(workspace.root()),
        broken: broken.map(|broken| broken.message.as_str()),
        manifest: &project.manifest,
        theme: &project.theme,
        look: project.look(),
        characters: characters.collect(),
        scenes: scenes.collect(),
        lore: lore.collect(),
        glossary: glossary.collect(),
        directives: own
            .map(|(name, own)| OwnDirective::new(name, own, project.directive_fields.get(name)))
            .collect(),
        calls: project
            .extensions
            .calls
            .iter()
            .map(|(target, spec)| OwnCall::new(target, spec))
            .collect(),
        collections: project
            .collections
            .iter()
            .map(|(name, known)| OwnCollection::new(name, known, report.records.get(name)))
            .collect(),
        animations: project.animations(),
        assets: project
            .asset_files()
            .map(|file| asset(file, report.places.get(file).map_or(&[], Vec::as_slice)))
            .collect(),
        copies: workspace.copies(),
        unresolved: report.unresolved.iter().map(missing).collect(),
        problems: problems(workspace, report.diagnostics.iter().chain(broken_at)),
        unsaved: workspace.unsaved().collect(),
        conflicts: workspace.conflicts().collect(),
        uses: report
            .variables
            .iter()
            .map(|(path, places)| (path.as_str(), places.iter().map(line).collect()))
            .collect(),
        custom_ui: project.has_custom_ui(),
        ui_parts: project
            .ui_parts()
            .map(|part| (part.name, part.file))
            .collect(),
    }
}

/// The first words of a page: its first line that is no heading, without the
/// signs of Markdown.
fn excerpt(body: &str) -> String {
    const LONGEST: usize = 120;
    let line = body
        .lines()
        .map(str::trim)
        .find(|line| line.chars().any(char::is_alphanumeric) && !line.starts_with('#'));
    let line = line
        .unwrap_or_default()
        .trim_start_matches(['-', '*', '>', '+', ' ']);
    let words = line.chars().filter(|c| !matches!(c, '*' | '`'));
    words.take(LONGEST).collect()
}

fn label(node: &Node) -> LabelInfo<'_> {
    LabelInfo {
        id: &node.id.label,
        title: node.title.as_deref(),
        line: (node.line as usize).saturating_sub(1),
        beats: node.beats,
        endings: node
            .endings
            .iter()
            .map(|ending| ending.id.as_str())
            .collect(),
        reachable: node.reachable,
        dead_end: node.dead_end,
    }
}

fn line(place: &AssetUse) -> Use<'_> {
    Use {
        file: &place.file,
        line: place.line.saturating_sub(1) as usize,
    }
}

fn missing(asset: &UnresolvedAsset) -> Missing<'_> {
    let first = asset.refs.first();
    let mut places = BTreeMap::new();
    for place in &asset.refs {
        *places.entry(place.file.as_str()).or_default() += 1;
    }
    Missing {
        kind: asset.kind,
        key: &asset.key,
        description: asset.description.as_deref(),
        expected: &asset.expected,
        uses: asset.refs.len(),
        places,
        file: first.map(|place| place.file.as_str()),
        line: first.map_or(0, |place| place.line.saturating_sub(1) as usize),
    }
}

/// What `expression` of the character `id` is drawn with in `dress`.
pub fn sprite(
    project: &Project,
    id: &str,
    expression: &str,
    dress: Dress<'_>,
) -> Option<SpriteFiles> {
    let sprite = project.sprite(id, expression, dress)?;
    Some(SpriteFiles {
        layers: sprite.layers,
        offsets: sprite.offsets,
        missing: sprite.missing,
        description: sprite.description,
    })
}

/// What a file of the game is, and what scripts call it.
pub(crate) fn called(file: &str) -> Option<(AssetKind, String)> {
    use AssetKind::*;
    let kinds = [
        Bg, Cg, Mask, Sprite, Face, Prop, Bgm, Bgs, Se, Voice, Video, Font, Ui, Effect, Transition,
        Particle,
    ];
    kinds.into_iter().find_map(|kind| {
        let key = file.strip_prefix(kind.directories()[0])?;
        let (key, extension) = key.rsplit_once('.')?;
        let fits = kind.extensions().contains(&extension);
        fits.then(|| (kind, key.to_owned()))
    })
}

fn asset<'a>(file: &'a str, places: &'a [FileUse]) -> AssetFile<'a> {
    let (kind, key) = called(file).unzip();
    AssetFile {
        file,
        kind,
        key: key.unwrap_or_else(|| file.trim_start_matches("assets/").to_owned()),
        uses: uses::counted(places),
    }
}

fn problems<'a>(
    workspace: &'a Workspace,
    diagnostics: impl Iterator<Item = &'a Diagnostic>,
) -> Vec<Problem<'a>> {
    let mut texts: BTreeMap<&str, Lines<'_>> = BTreeMap::new();
    let problems = diagnostics.map(|diagnostic| {
        let file = diagnostic.file.as_str();
        let range = match workspace.text(file) {
            Some(text) => (texts.entry(file).or_insert_with(|| Lines::new(text)))
                .range(diagnostic.span.start, diagnostic.span.end),
            // It could not be read.
            None => {
                let line = diagnostic.line.saturating_sub(1) as usize;
                let place = Position { line, column: 0 };
                Range {
                    start: place,
                    end: place,
                }
            }
        };
        Problem {
            code: diagnostic.code.as_str(),
            severity: diagnostic.severity,
            message: &diagnostic.message,
            help: diagnostic.help.as_deref(),
            file,
            range,
        }
    });
    problems.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_known_by_how_it_begins() {
        assert_eq!(
            excerpt("# The hill\n\n---\n\n- It is **high**, and `very_old`.\nMore."),
            "It is high, and very_old."
        );
        assert_eq!(excerpt("# The hill\n"), "");
        assert_eq!(excerpt(&"丘".repeat(300)).chars().count(), 120);
    }
}
