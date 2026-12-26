//! What is wrong between the files of a project.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_script::{
    Code, Diagnostic, Expr, Span, Value, ValueType,
    ast::{
        Action, AssignOp, Block, BlockKind, CallDirective, Dialogue, Directive, EFFECTS, Inline,
        InlineKind, JumpTarget, LabelCall, Subject, TRANSITIONS,
    },
    diagnostic::did_you_mean,
    expr::{BinaryOp, ExprError, ExprKind, evaluate, infer_type},
    name_fits, name_vars,
};
use serde::Serialize;

use crate::{
    assets::{AssetKind, AssetUse, FileUse, NamedBy, PROP_FOLDER, PROP_SUFFIX, UnresolvedAsset},
    character::{Character, Dress},
    extensions::ArgSpec,
    fields::FieldType,
    glossary::each,
    graph::{NodeId, StoryGraph},
    keyframes::ANIMATIONS,
    locals::{Env, Gives, Locals, Step},
    manifest::{LOCAL_PREFIX, PERSISTENT_PREFIX, TITLE_KEY, is_picture},
    model::ModelKind,
    project::{LoadedProject, Project, Scene},
    shipping::matches as fits,
    translation::{Texts, check_translations},
};

/// Everything known about the state of a project.
#[derive(Debug, Clone, Serialize)]
pub struct CheckReport {
    /// Every finding, by file and position.
    pub diagnostics: Vec<Diagnostic>,
    /// The assets still to be made.
    pub unresolved: Vec<UnresolvedAsset>,
    /// The story's graph.
    pub graph: StoryGraph,
    /// The lines of the scenes that read or change each variable.
    #[serde(skip)]
    pub variables: BTreeMap<String, Vec<AssetUse>>,
    /// The files the game shows and plays, and what for. A name that is put
    /// together at run time stands for every file it can mean.
    #[serde(skip)]
    pub files: BTreeMap<String, BTreeSet<AssetKind>>,
    /// The places that come to each file. One the game has only for the player
    /// to choose from, as a font, is in `files` and has none.
    #[serde(skip)]
    pub places: BTreeMap<String, Vec<FileUse>>,
}

impl CheckReport {
    /// Whether the project can be played as written: warnings are fine.
    pub fn is_playable(&self) -> bool {
        !self.diagnostics.iter().any(Diagnostic::is_error)
    }
}

/// Checks a project: the problems of its files, references between them,
/// types, assets, and the flow of the story.
pub fn check(loaded: &LoadedProject) -> CheckReport {
    let project = &loaded.project;
    let graph = StoryGraph::new(project);
    let locals = Locals::new(project);
    let mut checker = Checker {
        project,
        graph: &graph,
        locals: &locals,
        env: Env::default(),
        diagnostics: loaded.diagnostics.clone(),
        unresolved: BTreeMap::new(),
        beat_ids: BTreeMap::new(),
        variables: BTreeMap::new(),
        used: BTreeMap::new(),
        files: BTreeMap::new(),
        places: BTreeMap::new(),
    };
    checker.entry(&graph);
    checker.revisits(&graph);
    checker.hud();
    checker.look();
    checker.cards();
    checker.modules();
    checker.glossary();
    for scene in project.scenes() {
        for label in &scene.ast.labels {
            let mut env = locals.entry(&scene.id, &label.id);
            let mut see = |step: Step<'_>, env: &Env| checker.step(scene, step, env);
            locals.walk(project, scene, &label.body, &mut env, &mut see);
        }
    }
    checker.voices();
    checker.extras();
    checker.flow(&graph);
    checker.translations();
    let Checker {
        mut diagnostics,
        unresolved,
        variables,
        files,
        places,
        ..
    } = checker;
    let unresolved: Vec<UnresolvedAsset> = unresolved.into_values().collect();
    diagnostics.extend(unresolved.iter().map(|asset| missing(project, asset)));
    diagnostics.sort_by(|a, b| {
        (&a.file, a.span.start, a.code, &a.message).cmp(&(
            &b.file,
            b.span.start,
            b.code,
            &b.message,
        ))
    });
    CheckReport {
        diagnostics,
        unresolved,
        graph,
        variables,
        files,
        places,
    }
}

/// The warning for an unresolved asset, at its first reference.
fn missing(project: &Project, asset: &UnresolvedAsset) -> Diagnostic {
    let key = &asset.key;
    let kind = match asset.kind {
        AssetKind::Ui => "box picture",
        kind => kind.as_str(),
    };
    let steps = ["/mouth", "/blink"].iter().any(|end| key.ends_with(end));
    let instead = match asset.kind {
        AssetKind::Mask | AssetKind::Transition => "a dissolve",
        AssetKind::Effect | AssetKind::Particle => "nothing",
        AssetKind::Sprite if steps => "a still face",
        AssetKind::Model => "the picture of the card",
        AssetKind::Font => "the system's",
        AssetKind::Ui => "the preset's box",
        _ => "a placeholder",
    };
    let mut message = format!("no file for the {kind} `{key}`; {instead} stands in");
    if let Some(description) = &asset.description {
        message.push_str(&format!(" ({description})"));
    }
    let AssetUse { file, line, col } = &asset.refs[0];
    let scene = project.scene_in(file);
    let mut diagnostic = scene.map_or_else(
        || {
            let data = [&project.data.extensions, &project.data.theme]
                .into_iter()
                .flatten()
                .chain(project.data.components.values())
                .chain(project.data.characters.values())
                .chain(project.data.translations.values())
                .chain(project.data.cards.values())
                .find(|data| data.path == *file)
                .unwrap_or(&project.data.manifest);
            data.diagnostic(Code::UnresolvedAsset, data.span_at(*line, *col), &message)
        },
        |scene| {
            let start = scene.offset(*line, *col);
            let end = scene.source[start..]
                .find('\n')
                .map_or(scene.source.len(), |n| start + n);
            scene.diagnostic(Code::UnresolvedAsset, Span::new(start, end), &message)
        },
    );
    if !asset.expected.is_empty() {
        let add = format!("add {}", asset.expected.join(", "));
        let own = |names: Vec<&str>| did_you_mean(&asset.key, names).map(str::to_owned);
        let meant = match asset.kind {
            AssetKind::Effect => {
                let programs = project.effects().map(|(name, _)| name);
                let particles = project.particles.keys().map(String::as_str);
                own(EFFECTS
                    .into_iter()
                    .chain(programs)
                    .chain(particles)
                    .collect())
            }
            AssetKind::Transition => {
                let programs = project.transitions.keys().map(String::as_str);
                own(TRANSITIONS.into_iter().chain(programs).collect())
            }
            _ => None,
        };
        diagnostic.help = Some(match meant {
            Some(name) => format!("did you mean `{name}`? Otherwise {add}"),
            None => add,
        });
    }
    diagnostic
}

struct Checker<'a> {
    project: &'a Project,
    graph: &'a StoryGraph,
    locals: &'a Locals,
    /// The local values there are where it is looking.
    env: Env,
    diagnostics: Vec<Diagnostic>,
    unresolved: BTreeMap<(AssetKind, String), UnresolvedAsset>,
    /// Frozen ids and where they were first seen.
    beat_ids: BTreeMap<String, (String, u32)>,
    variables: BTreeMap<String, Vec<AssetUse>>,
    /// The keys of the pictures and the music that scripts use.
    used: BTreeMap<AssetKind, BTreeSet<String>>,
    files: BTreeMap<String, BTreeSet<AssetKind>>,
    places: BTreeMap<String, Vec<FileUse>>,
}

impl Checker<'_> {
    fn report(&mut self, scene: &Scene, code: Code, span: Span, message: String) {
        self.diagnostics.push(scene.diagnostic(code, span, message));
    }

    /// Reports an unknown name, with the known one it resembles.
    fn unknown<'n>(
        &mut self,
        scene: &Scene,
        code: Code,
        span: Span,
        what: &str,
        name: &str,
        known: impl IntoIterator<Item = &'n str>,
    ) {
        let mut diagnostic = scene.diagnostic(code, span, format!("{what} `{name}`"));
        diagnostic.help = did_you_mean(name, known).map(|known| format!("did you mean `{known}`?"));
        self.diagnostics.push(diagnostic);
    }

    fn entry(&mut self, graph: &StoryGraph) {
        let file = &self.project.data.manifest;
        let manifest = &self.project.manifest;
        let diagnostic = match self.project.scene(&manifest.entry_scene) {
            None => {
                let message = format!("there is no scene `{}`", manifest.entry_scene);
                file.at_key(Code::JumpTarget, "entry_scene", message)
            }
            Some(scene) if graph.node(&graph.entry).is_none() => {
                let message = format!("`{}` has no label `{}`", scene.file, manifest.entry_label);
                file.at_key(Code::JumpTarget, "entry_label", message)
            }
            Some(_) => return,
        };
        self.diagnostics.push(diagnostic);
    }

    /// What `kuroko.json` says of the map and the replays, against the labels
    /// there are.
    fn revisits(&mut self, graph: &StoryGraph) {
        let file = &self.project.data.manifest;
        let manifest = &self.project.manifest;
        let mut report = |code, key: &str, message, help: Option<String>| {
            let mut found = file.at_key(code, key, message);
            found.help = help;
            self.diagnostics.push(found);
        };
        let all: Vec<String> = graph.nodes.iter().map(|node| node.id.to_string()).collect();
        for hidden in &manifest.flowchart.hidden {
            if !all.contains(hidden) {
                let meant = did_you_mean(hidden, all.iter().map(String::as_str));
                let message = format!("there is no label `{hidden}` to leave out of the map");
                let help = meant.map(|known| format!("did you mean `{known}`?"));
                report(Code::JumpTarget, hidden, message, help);
            }
        }
        for replay in &manifest.replays {
            let (first, last) = (replay.start(), replay.end());
            let mut labels = [&first, &last].into_iter();
            let missing = labels.find(|label| graph.node(label).is_none());
            if let Some(missing) = missing {
                let labels = all.iter().map(String::as_str);
                let meant = did_you_mean(&missing.to_string(), labels);
                let title = &replay.title;
                let message = format!("the replay `{title}` needs a label `{missing}`");
                let help = meant.map(|known| format!("did you mean `{known}`?"));
                report(Code::JumpTarget, title, message, help);
                continue;
            }
            let message = if graph.between(&first, &last).is_empty() {
                format!("no way leads from `{first}` to `{last}`")
            } else if graph.node(&last).is_some_and(|node| node.beats == 0) {
                format!("there is nothing to read in `{last}`, where it would open")
            } else {
                continue;
            };
            let message = format!("the replay `{}` does not work: {message}", replay.title);
            report(Code::JumpTarget, &replay.title, message, None);
        }
    }

    fn hud(&mut self) {
        let Some(file) = &self.project.data.theme else {
            return;
        };
        for item in &self.project.theme.hud.items {
            let problem = match item.parse(file) {
                Err(diagnostic) => diagnostic,
                Ok(expr) => match self.infer(&expr) {
                    Ok(_) => continue,
                    Err(error) => {
                        let message = format!("in the HUD's `{}`: {error}", item.label);
                        file.at_key(Code::Variable, &item.expr, message)
                    }
                },
            };
            self.diagnostics.push(problem);
        }
    }

    /// Remembers that the game uses `file`.
    fn uses(&mut self, kind: AssetKind, file: &str) {
        match self.files.get_mut(file) {
            Some(kinds) => _ = kinds.insert(kind),
            None => _ = self.files.insert(file.to_owned(), BTreeSet::from([kind])),
        }
    }

    /// Remembers that a place comes to `file` by `key`.
    fn leads(
        &mut self,
        (kind, key): (AssetKind, &str),
        by: NamedBy,
        file: &str,
        at: Option<AssetUse>,
    ) {
        self.uses(kind, file);
        let key = key.to_owned();
        let place = FileUse { kind, key, by, at };
        let places = self.places.entry(file.to_owned()).or_default();
        if !places.contains(&place) {
            places.push(place);
        }
    }

    /// The pictures and the music that `kuroko.json` speaks of and no script
    /// uses, and the files it would have an export keep that are not there.
    fn extras(&mut self) {
        let manifest = &self.project.manifest;
        let file = &self.project.data.manifest;
        for pattern in &manifest.export.keep {
            let mut files = self.project.asset_files();
            if pattern.starts_with("assets/") && !files.any(|file| fits(pattern, file)) {
                let message = format!("no file is called `{pattern}`");
                let found = file.at_key(Code::UnresolvedAsset, pattern, message);
                self.diagnostics.push(found);
            }
        }
        let cgs = manifest.gallery.groups.iter().flat_map(|group| &group.cgs);
        let cgs = cgs.map(|key| (AssetKind::Cg, "shows the picture", key));
        let music = manifest.music.keys();
        let music = music.map(|key| (AssetKind::Bgm, "plays the music", key));
        for (kind, uses, key) in cgs.chain(music) {
            // The gallery has them all the same.
            if let Some(found) = self.project.asset(kind, key) {
                let lists = match kind {
                    AssetKind::Cg => "cgs",
                    _ => "music",
                };
                for span in file.mentions(lists, key) {
                    let (line, col) = file.line_col(span);
                    let file = file.path.clone();
                    let at = AssetUse { file, line, col };
                    self.leads((kind, key), NamedBy::Word, found, Some(at));
                }
            }
            let title = kind == AssetKind::Bgm && key == TITLE_KEY;
            let known = self.used.get(&kind);
            if known.is_some_and(|known| known.contains(key)) || title {
                continue;
            }
            let message = format!("no script {uses} `{key}`");
            let mut diagnostic = file.at_key(Code::UnknownReference, key, message);
            let known = known.into_iter().flatten().map(String::as_str);
            let meant = did_you_mean(key, known);
            diagnostic.help = meant.map(|known| format!("did you mean `{known}`?"));
            self.diagnostics.push(diagnostic);
        }
    }

    /// The game's icon, the fonts and pictures the theme names, and what the
    /// player finds by itself: the title screen's picture and music, and every
    /// font and effect.
    fn look(&mut self) {
        let project = self.project;
        for kind in [AssetKind::Bg, AssetKind::Bgm] {
            if let Some(file) = project.asset(kind, TITLE_KEY) {
                self.leads((kind, TITLE_KEY), NamedBy::Player, file, None);
            }
        }
        for name in project.particles.keys() {
            let file = &project.data.cards[&Project::expected_path(AssetKind::Particle, name)];
            if project.effects.contains_key(name) {
                let message =
                    format!("`{name}` is an effect, too: one of the two needs another name");
                let found = file.diagnostic(Code::Syntax, Span::default(), message);
                self.diagnostics.push(found);
            }
            for picture in &project.particles[name].pictures {
                let at = key_at(file, "pictures");
                if project.files.contains(picture) {
                    let named = (AssetKind::Particle, picture.as_str());
                    self.leads(named, NamedBy::Word, picture, Some(at));
                    continue;
                }
                self.missing_asset(
                    AssetKind::Particle,
                    picture,
                    None,
                    vec![picture.clone()],
                    at,
                );
            }
        }
        for kind in [
            AssetKind::Font,
            AssetKind::Effect,
            AssetKind::Transition,
            AssetKind::Particle,
        ] {
            for file in project.asset_files() {
                let format = file.rsplit_once('.').map(|(_, format)| format);
                if file.starts_with(kind.directories()[0])
                    && format.is_some_and(|format| kind.extensions().contains(&format))
                {
                    self.uses(kind, file);
                }
            }
        }
        // Another path is reported with the manifest.
        let icon = project.manifest.icon.as_deref();
        let icon = icon.filter(|icon| is_picture(icon));
        let icon = icon.map(|icon| (&project.data.manifest, "icon", (AssetKind::Ui, icon)));
        let theme = project.data.theme.iter().flat_map(|file| {
            let assets = project.theme.assets();
            assets.map(move |(kind, key)| (file, key, (kind, key)))
        });
        for (file, place, (kind, key)) in icon.into_iter().chain(theme) {
            let at = key_at(file, place);
            if let Some(found) = project.asset(kind, key) {
                self.leads((kind, key), NamedBy::Word, found, Some(at));
            } else {
                let expected = vec![Project::expected_path(kind, key)];
                self.missing_asset(kind, key, None, expected, at);
            }
        }
    }

    /// What is wrong with the entries of the glossary.
    fn glossary(&mut self) {
        let project = self.project;
        for entry in &project.glossary {
            let file = &project.data.glossary[&entry.key];
            if entry.text.is_empty() {
                let message = format!("the entry `{}` says nothing yet", entry.key);
                let found = file.diagnostic(Code::UnresolvedAsset, Span::default(), message);
                self.diagnostics.push(found);
            }
            for (code, message, help) in project.wrong_in_entry(&entry.text) {
                let mut wrong = file.diagnostic(code, Span::default(), message);
                wrong.help = help;
                self.diagnostics.push(wrong);
            }
        }
    }

    /// The voices that lines find by themselves: which ones are still to be
    /// recorded, and which files no line finds.
    fn voices(&mut self) {
        let project = self.project;
        if !project.manifest.audio.auto_voice {
            return;
        }
        let languages: Vec<&str> = project
            .translations()
            .map(|t| t.language.as_str())
            .collect();
        let mut known = BTreeSet::new();
        // By file: its first line without an id, and how many there are.
        let mut unnamed: BTreeMap<&str, (Span, usize)> = BTreeMap::new();
        for said in Texts::of(project).beats.iter().filter(|said| !said.menu) {
            let card = said.speaker.and_then(|name| project.cast.resolve(name));
            let wanted = said.voice.is_none() && card.is_some_and(|card| card.voiced);
            let span = said.texts[0].first().map_or(Span::default(), |i| *i.span);
            let Some(id) = said.id else {
                if wanted {
                    unnamed.entry(&said.scene.file).or_insert((span, 0)).1 += 1;
                }
                continue;
            };
            let key = format!("{}/{id}", said.scene.id);
            let told = languages.iter().map(|language| format!("{language}/{key}"));
            for key in told.chain([key.clone()]) {
                if let Some(file) = project.asset(AssetKind::Voice, &key) {
                    let at = use_at(said.scene, span);
                    self.leads((AssetKind::Voice, &key), NamedBy::Line, file, Some(at));
                }
                known.insert(key);
            }
            if wanted && project.asset(AssetKind::Voice, &key).is_none() {
                let expected = vec![Project::expected_path(AssetKind::Voice, &key)];
                let words = crate::beats::plain_text(said.texts[0]);
                let at = use_at(said.scene, span);
                self.missing_asset(AssetKind::Voice, &key, Some(words), expected, at);
            }
        }
        for (file, (span, count)) in unnamed {
            let Some(scene) = project.scene_in(file) else {
                continue;
            };
            let message = match count {
                1 => "a line here has no id, so no voice can be named after it".to_owned(),
                count => {
                    format!("{count} lines here have no id, so no voice can be named after them")
                }
            };
            let found = scene.diagnostic(Code::UnresolvedAsset, span, message);
            let help = "run `kuroko freeze-ids`";
            self.diagnostics.push(found.with_help(help));
        }
        let mut stray: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for key in project.asset_keys(AssetKind::Voice) {
            let Some((folder, name)) = key.rsplit_once('/') else {
                continue;
            };
            let scene = languages
                .iter()
                .find_map(|language| folder.strip_prefix(language)?.strip_prefix('/'))
                .unwrap_or(folder);
            let used = project.asset(AssetKind::Voice, &key);
            let used = used.is_some_and(|file| self.files.contains_key(file));
            if project.scene(scene).is_some() && !known.contains(&key) && !used {
                let names = stray.entry(folder.to_owned()).or_default();
                names.push(name.to_owned());
            }
        }
        for (folder, names) in stray {
            let folder = format!("{}{folder}/", AssetKind::Voice.directories()[0]);
            let shown = names.iter().take(5).map(|name| format!("`{name}`"));
            let mut shown = shown.collect::<Vec<_>>().join(", ");
            if names.len() > 5 {
                shown.push_str(&format!(" and {} more", names.len() - 5));
            }
            let message = format!("no line finds these voices in {folder}: {shown}");
            let file = &project.data.manifest;
            let found = file.at_key(Code::UnresolvedAsset, "auto_voice", message);
            let help = "a voice has the id of its line as its name";
            self.diagnostics.push(found.with_help(help));
        }
    }

    /// Expressions whose art is still to be made, used or not.
    fn cards(&mut self) {
        let project = self.project;
        for character in project.cast.iter() {
            let file = &project.data.characters[&character.id];
            for expression in character.expressions.keys() {
                let at = key_at(file, expression);
                self.sprite(&character.id, expression, at.clone());
                self.face(character, expression, at);
            }
            self.model(character);
            for (what, apart, files) in character.steps() {
                let (there, missing): (Vec<_>, Vec<_>) = files
                    .into_iter()
                    .partition(|path| project.files.contains(path));
                let at = key_at(file, what);
                let key = format!("{}/{what}", character.id);
                for file in &there {
                    let named = (AssetKind::Sprite, key.as_str());
                    self.leads(named, NamedBy::Word, file, Some(at.clone()));
                }
                if !missing.is_empty() && (!apart || there.is_empty()) {
                    self.missing_asset(AssetKind::Sprite, &key, None, missing, at);
                }
            }
        }
    }

    /// The model of a character, with what belongs to it.
    fn model(&mut self, card: &Character) {
        let project = self.project;
        let Some(model) = &card.model else { return };
        let files = project.model_files(&model.file);
        let at = key_at(&project.data.characters[&card.id], "model");
        for file in &files {
            let named = (AssetKind::Model, card.id.as_str());
            self.leads(named, NamedBy::Word, file, Some(at.clone()));
        }
        if !files.contains(&model.file.as_str()) {
            let expected = vec![model.file.clone()];
            self.missing_asset(AssetKind::Model, &card.id, None, expected, at);
        }
    }

    /// The face of an expression beside the text.
    fn face(&mut self, card: &Character, expression: &str, at: AssetUse) {
        let faces = card.dresses();
        let faces = faces.filter_map(|dress| self.project.face(&card.id, expression, dress));
        let faces: Vec<_> = faces.filter(|face| face.cut.is_none()).collect();
        let mut expected = Vec::new();
        let key = format!("{}/{expression}", card.id);
        for face in faces {
            for file in &face.layers {
                let named = (AssetKind::Face, key.as_str());
                self.leads(named, NamedBy::Word, file, Some(at.clone()));
            }
            expected.extend(face.missing);
        }
        expected.dedup();
        if !expected.is_empty() {
            self.missing_asset(AssetKind::Face, &key, None, expected, at);
        }
    }

    fn modules(&mut self) {
        let project = self.project;
        let Some(file) = &project.data.extensions else {
            return;
        };
        for (target, spec) in &project.extensions.calls {
            let own = spec.component.as_ref();
            let own = own.and_then(|path| project.data.components.get(path));
            let file = own.unwrap_or(file);
            let path = spec.module_path();
            if !project.files.contains(&path) {
                let (line, col) = file.line_col(file.find_key(target));
                let at = AssetUse {
                    file: file.path.clone(),
                    line,
                    col,
                };
                self.missing_asset(AssetKind::Module, target, None, vec![path], at);
            }
        }
    }

    fn translations(&mut self) {
        let (found, voices) = check_translations(self.project);
        self.diagnostics.extend(found);
        for (key, at) in voices {
            if let Some(found) = self.project.asset(AssetKind::Voice, &key) {
                self.leads((AssetKind::Voice, &key), NamedBy::Word, found, Some(at));
            } else {
                let expected = vec![Project::expected_path(AssetKind::Voice, &key)];
                self.missing_asset(AssetKind::Voice, &key, None, expected, at);
            }
        }
    }

    fn flow(&mut self, graph: &StoryGraph) {
        for node in &graph.nodes {
            let Some(scene) = self.project.scene(&node.id.scene) else {
                continue;
            };
            let Some(label) = scene.label(&node.id.label) else {
                continue;
            };
            // A label implied by leading content has no heading to point at.
            let mut span = *label.span;
            if label.implicit {
                span = label.body.first().map_or(span, |block| *block.span);
            }
            let id = &node.id.label;
            if !node.reachable {
                let message = format!("nothing leads to the label `{id}`");
                self.report(scene, Code::UnreachableLabel, span, message);
            }
            if node.dead_end {
                let message = format!("the story can stop at the end of `{id}` without an ending");
                self.diagnostics.push(
                    scene
                        .diagnostic(Code::DeadEnd, span, message)
                        .with_help("end every branch with `@jump`, `@ending` or `@return`"),
                );
            }
        }
    }

    /// Looks at one part of a label, `env` being what is local there.
    fn step(&mut self, scene: &Scene, step: Step<'_>, env: &Env) {
        self.env.clone_from(env);
        match step {
            Step::Block(block) => self.block(scene, block),
            Step::Condition(condition) => self.condition(scene, condition),
            Step::Option(label) => self.text(scene, label),
            Step::Directive(directive, span) => self.directive(scene, directive, span),
        }
    }

    fn block(&mut self, scene: &Scene, block: &Block) {
        if let Some(id) = &block.id {
            let line = scene.line_col(id.span.start).0;
            let first = (scene.file.clone(), line);
            match self.beat_ids.get(&id.id) {
                None => {
                    self.beat_ids.insert(id.id.clone(), first);
                }
                Some((file, line)) => {
                    let message =
                        format!("the beat id `{}` is already used at {file}:{line}", id.id);
                    self.report(scene, Code::Syntax, *id.span, message);
                }
            }
        }
        match &block.kind {
            BlockKind::Dialogue(dialogue) => self.dialogue(scene, dialogue),
            BlockKind::Narration(text) => self.text(scene, text),
            // Their parts come one by one.
            BlockKind::Directive(_) | BlockKind::If(_) | BlockKind::Choice(_) => {}
            BlockKind::Comment(_) | BlockKind::Invalid(_) => {}
        }
    }

    /// The staging among the words of a line.
    fn actions(&mut self, scene: &Scene, actions: &[Action]) {
        for action in actions {
            for part in action.directive.parts() {
                self.directive(scene, part, *action.span);
            }
        }
    }

    fn dialogue(&mut self, scene: &Scene, dialogue: &Dialogue) {
        let span = *dialogue.speaker_span;
        if let Some(id) = self.character(scene, &dialogue.speaker, span)
            && let Some(expression) = &dialogue.expression
        {
            self.name(scene, expression, span);
            self.sprite(&id, expression, use_at(scene, span));
        }
        if let Some(voice) = &dialogue.voice {
            self.asset(scene, AssetKind::Voice, voice, None, span);
        }
        self.text(scene, &dialogue.text);
    }

    fn text(&mut self, scene: &Scene, inlines: &[Inline]) {
        each(inlines, &mut |inline| match &inline.kind {
            InlineKind::Var(path) => {
                self.variable(scene, path, *inline.span);
                if self.variable_type(path).is_none() {
                    self.undeclared(scene, path, *inline.span);
                }
            }
            InlineKind::Do(actions) => self.actions(scene, actions),
            _ => {}
        });
        for (span, message, help) in self.project.unknown_names(inlines) {
            let mut wrong = scene.diagnostic(Code::UnknownReference, span, message);
            wrong.help = help;
            self.diagnostics.push(wrong);
        }
    }

    fn directive(&mut self, scene: &Scene, directive: &Directive, span: Span) {
        let mut asset = |kind, key: &str, description: &Option<String>| {
            self.asset(scene, kind, key, description.clone(), span);
        };
        if let Directive::Bg { transition, .. } | Directive::Cg { transition, .. } = directive
            && let Some(transition) = transition
        {
            if let Some(mask) = &transition.mask {
                asset(AssetKind::Mask, AssetKind::Mask.key(mask), &None);
            }
            if !TRANSITIONS.contains(&transition.name.as_str()) {
                asset(AssetKind::Transition, &transition.name, &None);
            }
        }
        match directive {
            Directive::Bg {
                key, description, ..
            } => asset(AssetKind::Bg, key, description),
            Directive::Cg {
                key, description, ..
            } => asset(AssetKind::Cg, key, description),
            Directive::Video { key, .. } => asset(AssetKind::Video, key, &None),
            Directive::Bgm { key, next, .. } => {
                asset(AssetKind::Bgm, key, &None);
                if let Some(next) = next {
                    asset(AssetKind::Bgm, next, &None);
                }
            }
            Directive::Bgs { key, .. } => asset(AssetKind::Bgs, key, &None),
            Directive::Se { key, .. } => asset(AssetKind::Se, key, &None),
            Directive::Voice { key, character } => {
                asset(AssetKind::Voice, key, &None);
                if let Some(character) = character {
                    self.character(scene, character, span);
                }
            }
            Directive::Mode {
                own: Some(character),
                ..
            } => {
                self.character(scene, character, span);
            }
            Directive::Prop {
                key: Some(key),
                description,
                clear,
                ..
            } => match clear {
                true => self.name(scene, key, span),
                false => asset(AssetKind::Prop, key, description),
            },
            Directive::Show {
                character,
                expression,
                outfit,
                pose,
                ..
            } => {
                let Some(id) = self.character(scene, character, span) else {
                    return;
                };
                self.dress(scene, &id, outfit.as_deref(), pose.as_deref(), span);
                let card = self.project.cast.get(&id);
                let default = card.and_then(|card| card.default_expression());
                let expression = expression.as_deref().or(default).unwrap_or("normal");
                self.name(scene, expression, span);
                self.sprite(&id, expression, use_at(scene, span));
            }
            Directive::Move { character, .. }
            | Directive::Hide {
                character: Some(character),
                ..
            } => {
                self.character(scene, character, span);
            }
            Directive::Set {
                var,
                var_span,
                op,
                value,
            } => {
                self.assignment(scene, var, **var_span, *op, value);
            }
            Directive::Local { value, .. } => _ = self.typed(scene, value),
            Directive::Random {
                var,
                var_span,
                low,
                high,
            } => self.random(scene, var, **var_span, [low, high]),
            Directive::Jump(target) => _ = self.target(scene, target, span),
            Directive::CallLabel(call) => self.call_label(scene, call, span),
            Directive::Return { value: Some(value) } => _ = self.typed(scene, value),
            Directive::Call(call) => self.call(scene, call, span),
            Directive::Animate { on, animation, .. } => {
                self.subject(scene, on, span);
                if let Some(name) = animation {
                    self.animation(scene, on, name, span);
                }
            }
            Directive::Fx { effect, on, .. } => {
                if let Some(on) = on {
                    self.subject(scene, on, span);
                    if self.project.is_particles(effect) {
                        let message = format!("`{effect}` falls over the whole stage, not `{on}`");
                        self.report(scene, Code::UnknownReference, span, message);
                    }
                }
                let own = &self.project;
                let known = EFFECTS.contains(&effect.as_str())
                    || own.is_particles(effect)
                    || own.effects.contains_key(effect);
                if !known {
                    let expected = [AssetKind::Effect, AssetKind::Particle];
                    let expected = expected.map(|kind| Project::expected_path(kind, effect));
                    let at = use_at(scene, span);
                    self.missing_asset(AssetKind::Effect, effect, None, expected.into(), at);
                }
            }
            Directive::Hide {
                character: None, ..
            }
            | Directive::Prop { .. }
            | Directive::Camera { .. }
            | Directive::Stop { .. }
            | Directive::Mode { own: None, .. }
            | Directive::Hud { .. }
            | Directive::Wait { .. }
            | Directive::Ending { .. }
            | Directive::Return { value: None } => {}
            // What it stands for comes by itself.
            Directive::Custom(_) => {}
        }
    }

    /// What an animation or an effect is on.
    fn subject(&mut self, scene: &Scene, on: &Subject, span: Span) {
        match on {
            Subject::Character(name) => _ = self.character(scene, name, span),
            Subject::Prop(key) => self.name(scene, key, span),
            Subject::Camera => {}
        }
    }

    /// An animation of the project's, and whether what it is on can follow it.
    fn animation(&mut self, scene: &Scene, on: &Subject, name: &str, span: Span) {
        let Some(animation) = self.project.animations.get(name) else {
            let known = self.project.animations.keys().map(String::as_str);
            let what = "there is no animation";
            self.unknown(scene, Code::UnknownReference, span, what, name, known);
            if let Some(diagnostic) = self.diagnostics.last_mut()
                && diagnostic.help.is_none()
            {
                diagnostic.help = Some(format!("add {ANIMATIONS}{name}.yaml"));
            }
            return;
        };
        if *on == Subject::Camera {
            let tracks = [
                ("opacity", animation.opacity.is_empty()),
                ("tint", animation.tint.is_empty()),
            ];
            for (track, _) in tracks.into_iter().filter(|(_, empty)| !empty) {
                let message = format!("the camera does not follow the `{track}` of `{name}`");
                self.report(scene, Code::UnknownReference, span, message);
            }
        }
    }

    /// The node of a label that the story goes to, or a report that there is none.
    fn target(&mut self, scene: &Scene, target: &JumpTarget, span: Span) -> Option<NodeId> {
        let id = target.scene.as_ref().unwrap_or(&scene.id);
        match self.project.scene(id) {
            None => {
                let known = self.project.scenes.keys().map(String::as_str);
                let what = "there is no scene";
                self.unknown(scene, Code::JumpTarget, span, what, id, known);
                None
            }
            Some(to) if to.label(&target.label).is_none() => {
                let what = format!("the scene `{id}` has no label");
                let known = to.ast.labels.iter().map(|label| label.id.as_str());
                self.unknown(scene, Code::JumpTarget, span, &what, &target.label, known);
                None
            }
            Some(_) => Some(NodeId::new(id, &target.label)),
        }
    }

    fn call_label(&mut self, scene: &Scene, call: &LabelCall, span: Span) {
        for (_, value) in &call.args {
            self.typed(scene, value);
        }
        let found = self.target(scene, &call.target, span);
        let node = found.and_then(|id| self.graph.node(&id));
        let comes_back = node.is_some_and(|node| node.returns);
        let target = &call.target;
        if node.is_some() && !comes_back {
            let message = format!("the story never comes back from `{target}`");
            let found = scene.diagnostic(Code::DeadEnd, span, message);
            let help = "end it with `@return`, or go there with `@jump`";
            self.diagnostics.push(found.with_help(help));
        }
        let Some(var) = &call.bind else { return };
        self.variable(scene, var, span);
        let declared = self.project.manifest.variable_type(var);
        if declared.is_none() && !var.starts_with(LOCAL_PREFIX) {
            return self.undeclared(scene, var, span);
        }
        if !comes_back {
            return;
        }
        let Gives { value, nothing } = self.locals.gives(scene, target);
        let message = match (value, declared) {
            (None, _) if nothing => {
                format!("`{target}` returns nothing to store in `{var}`")
            }
            (Some(_), _) if nothing => {
                format!("not every way through `{target}` returns something to store in `{var}`")
            }
            (Some(Some(value)), Some(declared)) if !declared.accepts(value) => {
                format!("`{var}` is declared {declared}, but `{target}` returns {value}")
            }
            _ => return,
        };
        let found = scene.diagnostic(Code::Variable, span, message);
        self.diagnostics.push(match nothing {
            true => found.with_help("end it with `@return <value>`"),
            false => found,
        });
    }

    fn random(&mut self, scene: &Scene, var: &str, at: Span, ends: [&Expr; 2]) {
        self.variable(scene, var, at);
        let declared = self.project.manifest.variable_type(var);
        if declared.is_none() && !var.starts_with(LOCAL_PREFIX) {
            self.undeclared(scene, var, at);
        }
        if let Some(declared) = declared.filter(|declared| !declared.accepts(ValueType::Int)) {
            let message = format!("`{var}` is declared {declared}, but this is a whole number");
            self.report(scene, Code::Variable, at, message);
        }
        for end in ends {
            if let Some(found) = self.typed(scene, end)
                && found != ValueType::Int
            {
                let message = format!("a range has whole numbers at its ends, this is {found}");
                self.report(scene, Code::Variable, *end.span, message);
            }
        }
        let ends = ends.map(|end| evaluate(end, &|_| None).ok());
        if let [Some(Value::Int(low)), Some(Value::Int(high))] = ends
            && low > high
        {
            let message = format!("nothing is between {low} and {high}: the lower one comes first");
            self.report(scene, Code::Variable, at, message);
        }
    }

    /// Resolves a character's name, or reports it.
    fn character(&mut self, scene: &Scene, name: &str, span: Span) -> Option<String> {
        let cast = &self.project.cast;
        let found = cast.resolve(name).map(|character| character.id.clone());
        if found.is_none() {
            let what = "there is no character";
            self.unknown(
                scene,
                Code::UnknownReference,
                span,
                what,
                name,
                cast.names(),
            );
        }
        found
    }

    /// The variables in the name of something staged.
    fn name(&mut self, scene: &Scene, name: &str, span: Span) {
        for path in name_vars(name) {
            self.variable(scene, path, span);
            match self.variable_type(path) {
                None => self.undeclared(scene, path, span),
                Some(Some(ValueType::List)) => {
                    let message = format!("`{path}` is a list, which cannot be part of a name");
                    self.report(scene, Code::Variable, span, message);
                }
                Some(_) => {}
            }
        }
    }

    /// Reports an outfit or a pose that the card does not list.
    fn dress(
        &mut self,
        scene: &Scene,
        id: &str,
        outfit: Option<&str>,
        pose: Option<&str>,
        span: Span,
    ) {
        let project = self.project;
        let Some(card) = project.cast.get(id) else {
            return;
        };
        let given = [
            ("outfit", outfit, &card.outfits),
            ("pose", pose, &card.poses),
        ];
        for (what, name, known) in given {
            let Some(name) = name else { continue };
            self.name(scene, name, span);
            if known.iter().any(|known| name_fits(name, known)) {
                continue;
            }
            let known = known.iter().map(String::as_str);
            let message = format!("`{id}` has no {what}");
            self.unknown(scene, Code::UnknownReference, span, &message, name, known);
            if let Some(diagnostic) = self.diagnostics.last_mut()
                && diagnostic.help.is_none()
            {
                diagnostic.help = Some(format!("list it under `{what}s` in characters/{id}.yaml"));
            }
        }
    }

    /// The type of a variable, or `None` when there is none here. The type of a
    /// local value can be another one on each way here.
    fn variable_type(&self, path: &str) -> Option<Option<ValueType>> {
        match path.strip_prefix(LOCAL_PREFIX) {
            Some(name) => self.env.get(name),
            None => self.project.manifest.variable_type(path).map(Some),
        }
    }

    /// Notes that a line has to do with a variable of the story.
    fn variable(&mut self, scene: &Scene, path: &str, span: Span) {
        if path.starts_with(LOCAL_PREFIX) {
            return;
        }
        let place = use_at(scene, span);
        let uses = self.variables.entry(path.to_owned()).or_default();
        if !uses
            .iter()
            .any(|known| (&known.file, known.line) == (&place.file, place.line))
        {
            uses.push(place);
        }
    }

    fn infer(&self, expr: &Expr) -> Result<ValueType, ExprError> {
        infer_type(expr, &|path| self.variable_type(path).flatten())
    }

    /// The type of `expr`, or a report of what is wrong with it.
    fn typed(&mut self, scene: &Scene, expr: &Expr) -> Option<ValueType> {
        // Every undeclared variable is worth its own report; inference stops at one.
        let mut undeclared = Vec::new();
        let mut unsure = false;
        expr.visit_vars(&mut |path, span| {
            self.variable(scene, path, span);
            match self.variable_type(path) {
                None => undeclared.push((path.to_owned(), span)),
                Some(known) => unsure |= known.is_none(),
            }
        });
        for (path, span) in &undeclared {
            self.undeclared(scene, path, *span);
        }
        if unsure || !undeclared.is_empty() {
            return None;
        }
        match self.infer(expr) {
            Ok(found) => Some(found),
            Err(error) => {
                self.report(scene, Code::Variable, error.span, error.message);
                None
            }
        }
    }

    fn condition(&mut self, scene: &Scene, expr: &Expr) {
        if let Some(found) = self.typed(scene, expr)
            && found != ValueType::Bool
        {
            let message = format!("a condition is a bool, this is {found}");
            self.report(scene, Code::Variable, *expr.span, message);
        }
    }

    fn undeclared(&mut self, scene: &Scene, path: &str, span: Span) {
        if let Some(name) = path.strip_prefix(LOCAL_PREFIX) {
            let message = format!("`{path}` has no value here, or not on every way");
            let mut found = scene.diagnostic(Code::Variable, span, message);
            found.help = Some(match did_you_mean(name, self.env.names()) {
                Some(known) => format!("did you mean `{LOCAL_PREFIX}{known}`?"),
                None => format!(
                    "set it first with `@local {name} = …`, or give it with the `@call`: \
                     `({name}=…)`"
                ),
            });
            self.diagnostics.push(found);
            return;
        }
        let declared: BTreeSet<String> = self.project.manifest.variable_paths().collect();
        let what = "undeclared variable";
        let known = declared.iter().map(String::as_str);
        self.unknown(scene, Code::Variable, span, what, path, known);
        if let Some(diagnostic) = self.diagnostics.last_mut()
            && diagnostic.help.is_none()
        {
            let section = match path.starts_with(PERSISTENT_PREFIX) {
                true => "persistent_variables",
                false => "variables",
            };
            diagnostic.help = Some(format!("declare it under `{section}` in kuroko.json"));
        }
    }

    fn assignment(&mut self, scene: &Scene, var: &str, at: Span, op: AssignOp, value: &Expr) {
        self.variable(scene, var, at);
        let declared = self.variable_type(var);
        if declared.is_none() {
            self.undeclared(scene, var, at);
        }
        let (Some(found), Some(Some(declared))) = (self.typed(scene, value), declared) else {
            return;
        };
        let op_symbol = op.symbol();
        let result = match op {
            AssignOp::Set => Some(found),
            AssignOp::Add => BinaryOp::Add.result_type(declared, found),
            AssignOp::Sub => BinaryOp::Sub.result_type(declared, found),
            AssignOp::Mul => BinaryOp::Mul.result_type(declared, found),
        };
        let message = match result {
            None => format!("`{op_symbol}` does not apply to {declared} and {found}"),
            // What is local has the type of what it is given.
            Some(result) if !declared.accepts(result) && !var.starts_with(LOCAL_PREFIX) => {
                format!("`{var}` is declared {declared}, but this is {result}")
            }
            Some(_) => return,
        };
        self.report(scene, Code::Variable, *value.span, message);
    }

    fn call(&mut self, scene: &Scene, call: &CallDirective, span: Span) {
        let calls = &self.project.extensions.calls;
        let target = &call.target;
        let Some(spec) = calls.get(target) else {
            let what = "ui/extensions.json does not register";
            let known = calls.keys().map(String::as_str);
            self.unknown(scene, Code::UnknownReference, span, what, target, known);
            for (_, value) in &call.args {
                self.typed(scene, value);
            }
            return;
        };
        for (name, value) in &call.args {
            let found = self.typed(scene, value);
            let Some(arg) = spec.args_schema.get(name) else {
                let what = format!("`{target}` has no argument");
                let known = spec.args_schema.keys().map(String::as_str);
                self.unknown(scene, Code::Variable, *value.span, &what, name, known);
                continue;
            };
            if let ExprKind::Literal(Value::String(named)) = &value.kind {
                self.named(scene, arg, named, *value.span);
            }
            if let Some(found) = found.filter(|found| !arg.value_type().accepts(*found)) {
                let expected = arg.value_type();
                let message = format!("`{name}` of `{target}` is {expected}, but this is {found}");
                self.report(scene, Code::Variable, *value.span, message);
            }
        }
        for (name, arg) in &spec.args_schema {
            if !arg.optional && !call.args.iter().any(|(given, _)| given == name) {
                let message = format!("`{target}` needs the argument `{name}`");
                self.report(scene, Code::Variable, span, message);
            }
        }
        let Some(var) = &call.bind else { return };
        self.variable(scene, var, span);
        let returned = spec.returns_schema.as_ref().map(|schema| schema.value_type);
        let message = match (self.project.manifest.variable_type(var), returned) {
            (None, Some(_)) if var.starts_with(LOCAL_PREFIX) => return,
            (None, _) if !var.starts_with(LOCAL_PREFIX) => {
                return self.undeclared(scene, var, span);
            }
            (_, None) => format!("`{target}` returns nothing to store in `{var}`"),
            (Some(declared), Some(returned)) if !declared.accepts(returned) => {
                format!("`{var}` is declared {declared}, but `{target}` returns {returned}")
            }
            _ => return,
        };
        self.report(scene, Code::Variable, span, message);
    }

    /// What an argument names, where it says which it is.
    fn named(&mut self, scene: &Scene, arg: &ArgSpec, name: &str, span: Span) {
        match (arg.field_type, arg.kind) {
            (FieldType::Asset, Some(kind)) => self.asset(scene, kind, name, None, span),
            (FieldType::Character, _) => _ = self.character(scene, name, span),
            (FieldType::Label, _) => match name.split_once('#') {
                Some((id, label)) => {
                    let target = JumpTarget {
                        scene: (!id.is_empty()).then(|| id.to_owned()),
                        label: label.to_owned(),
                    };
                    self.target(scene, &target, span);
                }
                None => {
                    let message = format!("`{name}` is no label: write `#label` or `scene#label`");
                    self.report(scene, Code::JumpTarget, span, message);
                }
            },
            _ => {}
        }
    }

    fn sprite(&mut self, id: &str, expression: &str, at: AssetUse) {
        let key = format!("{id}/{expression}");
        let project = self.project;
        // What the card has is looked at with the card.
        if name_vars(expression).next().is_some()
            && let Some(card) = project.cast.get(id)
            && card
                .expressions
                .keys()
                .any(|known| name_fits(expression, known))
        {
            return;
        }
        let dresses = project
            .cast
            .get(id)
            .into_iter()
            .flat_map(Character::dresses);
        let sprites: Vec<_> = dresses
            .filter_map(|dress| project.sprite(id, expression, dress))
            .collect();
        for file in sprites.iter().flat_map(|sprite| &sprite.layers) {
            let named = (AssetKind::Sprite, key.as_str());
            self.leads(named, NamedBy::Word, file, Some(at.clone()));
        }
        // Nobody sees the pictures where every player shows the model.
        let model = project.model(id, expression, Dress::default());
        let kind = model.and_then(|model| ModelKind::of(&model.file));
        if kind.is_some_and(ModelKind::is_everywhere) {
            return;
        }
        let mut expected = Vec::new();
        for path in sprites.iter().flat_map(|sprite| &sprite.missing) {
            if !expected.contains(path) {
                expected.push(path.clone());
            }
        }
        let description = sprites
            .first()
            .and_then(|sprite| sprite.description.clone());
        if !sprites.is_empty() && expected.is_empty() && description.is_none() {
            return;
        }
        let expected = match expected.is_empty() {
            true => vec![format!("assets/chars/{id}_{expression}.png")],
            false => expected,
        };
        self.missing_asset(AssetKind::Sprite, &key, description, expected, at);
    }

    fn asset(
        &mut self,
        scene: &Scene,
        kind: AssetKind,
        key: &str,
        description: Option<String>,
        span: Span,
    ) {
        self.name(scene, key, span);
        let choices = match name_vars(key).next() {
            Some(_) => self.project.asset_choices(kind, key),
            None => vec![key.to_owned()],
        };
        let found = match name_vars(key).next() {
            Some(_) => !choices.is_empty(),
            None => self.project.asset(kind, key).is_some(),
        };
        let project = self.project;
        let at = use_at(scene, span);
        let by = match name_vars(key).next() {
            Some(_) => NamedBy::Pattern,
            None => NamedBy::Word,
        };
        for choice in &choices {
            if let Some(file) = project.asset(kind, choice) {
                self.leads((kind, key), by, file, Some(at.clone()));
            }
            if kind == AssetKind::Prop
                && let Some(frames) = project.props.get(choice)
            {
                let card = format!("{PROP_FOLDER}{choice}{PROP_SUFFIX}");
                self.leads((kind, key), by, &card, Some(at.clone()));
                let there = |file: &&String| project.files.contains(*file);
                let (there, missing): (Vec<_>, Vec<_>) = frames.files.iter().partition(there);
                for file in there {
                    self.leads((kind, key), by, file, Some(at.clone()));
                }
                if !missing.is_empty() {
                    let missing = missing.into_iter().cloned().collect();
                    self.missing_asset(kind, choice, description, missing, at);
                    return;
                }
            }
        }
        if matches!(kind, AssetKind::Cg | AssetKind::Bgm) {
            self.used.entry(kind).or_default().extend(choices);
        }
        if !found {
            let expected = vec![Project::expected_path(kind, key)];
            self.missing_asset(kind, key, description, expected, at);
        }
    }

    fn missing_asset(
        &mut self,
        kind: AssetKind,
        key: &str,
        description: Option<String>,
        expected: Vec<String>,
        at: AssetUse,
    ) {
        let entry = self
            .unresolved
            .entry((kind, key.to_owned()))
            .or_insert_with(|| {
                let key = key.to_owned();
                UnresolvedAsset {
                    kind,
                    key,
                    description: None,
                    expected,
                    refs: Vec::new(),
                }
            });
        if entry.description.is_none() {
            entry.description = description;
        }
        entry.refs.push(at);
    }
}

/// Where a data file has `key`.
fn key_at(file: &crate::data::DataFile, key: &str) -> AssetUse {
    let (line, col) = file.line_col(file.find_key(key));
    AssetUse {
        file: file.path.clone(),
        line,
        col,
    }
}

fn use_at(scene: &Scene, span: Span) -> AssetUse {
    let (line, col) = scene.line_col(span.start);
    AssetUse {
        file: scene.file.clone(),
        line,
        col,
    }
}
