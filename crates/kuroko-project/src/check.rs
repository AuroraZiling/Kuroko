//! What is wrong between the files of a project.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_script::{
    Code, Diagnostic, Expr, Span, ValueType,
    ast::{
        Action, AssignOp, Block, BlockKind, CallDirective, Dialogue, Directive, EFFECTS, Inline,
        InlineKind,
    },
    diagnostic::did_you_mean,
    expr::{BinaryOp, ExprError, infer_type},
    name_fits, name_vars,
};
use serde::Serialize;

use crate::{
    assets::{AssetKind, AssetUse, UnresolvedAsset},
    character::Character,
    graph::StoryGraph,
    manifest::{PERSISTENT_PREFIX, TITLE_KEY, is_picture},
    project::{LoadedProject, Project, Scene},
    shipping::matches as fits,
    translation::check_translations,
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
    let mut checker = Checker {
        project,
        diagnostics: loaded.diagnostics.clone(),
        unresolved: BTreeMap::new(),
        beat_ids: BTreeMap::new(),
        variables: BTreeMap::new(),
        used: BTreeMap::new(),
        files: BTreeMap::new(),
    };
    checker.entry(&graph);
    checker.hud();
    checker.look();
    checker.cards();
    checker.modules();
    for scene in project.scenes() {
        for label in &scene.ast.labels {
            checker.blocks(scene, &label.body);
        }
    }
    checker.extras();
    checker.flow(&graph);
    checker.translations();
    let Checker {
        mut diagnostics,
        unresolved,
        variables,
        files,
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
    }
}

/// The warning for an unresolved asset, at its first reference.
fn missing(project: &Project, asset: &UnresolvedAsset) -> Diagnostic {
    let key = &asset.key;
    let kind = match asset.kind {
        AssetKind::Ui => "box picture",
        kind => kind.as_str(),
    };
    let instead = match asset.kind {
        AssetKind::Mask => "a dissolve",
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
                .chain(project.data.characters.values())
                .chain(project.data.translations.values())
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
        let own = project.effects().map(|(name, _)| name);
        let meant = match asset.kind {
            AssetKind::Effect => did_you_mean(&asset.key, EFFECTS.into_iter().chain(own)),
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
    diagnostics: Vec<Diagnostic>,
    unresolved: BTreeMap<(AssetKind, String), UnresolvedAsset>,
    /// Frozen ids and where they were first seen.
    beat_ids: BTreeMap<String, (String, u32)>,
    variables: BTreeMap<String, Vec<AssetUse>>,
    /// The keys of the pictures and the music that scripts use.
    used: BTreeMap<AssetKind, BTreeSet<String>>,
    files: BTreeMap<String, BTreeSet<AssetKind>>,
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
                self.uses(kind, found);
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
                self.uses(kind, file);
            }
        }
        for kind in [AssetKind::Font, AssetKind::Effect] {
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
            if let Some(found) = project.asset(kind, key) {
                self.uses(kind, found);
            } else {
                let (line, col) = file.line_col(file.find_key(place));
                let at = AssetUse {
                    file: file.path.clone(),
                    line,
                    col,
                };
                let expected = vec![Project::expected_path(kind, key)];
                self.missing_asset(kind, key, None, expected, at);
            }
        }
    }

    /// Expressions whose art is still to be made, used or not.
    fn cards(&mut self) {
        let project = self.project;
        for character in project.cast.iter() {
            let file = &project.data.characters[&character.id];
            for expression in character.expressions.keys() {
                let (line, col) = file.line_col(file.find_key(expression));
                let at = AssetUse {
                    file: file.path.clone(),
                    line,
                    col,
                };
                self.sprite(&character.id, expression, at);
            }
        }
    }

    fn modules(&mut self) {
        let project = self.project;
        let Some(file) = &project.data.extensions else {
            return;
        };
        for (target, spec) in &project.extensions.calls {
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
                self.uses(AssetKind::Voice, found);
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

    fn blocks(&mut self, scene: &Scene, blocks: &[Block]) {
        for block in blocks {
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
                BlockKind::Comment(_) | BlockKind::Invalid(_) => {}
                BlockKind::Directive(directive) => self.directive(scene, directive, *block.span),
                BlockKind::Dialogue(dialogue) => self.dialogue(scene, dialogue),
                BlockKind::Narration(text) => self.text(scene, text),
                BlockKind::If(block) => {
                    for branch in &block.branches {
                        if let Some(condition) = &branch.condition {
                            self.condition(scene, condition);
                        }
                        self.blocks(scene, &branch.body);
                    }
                }
                BlockKind::Choice(choice) => {
                    for option in &choice.options {
                        self.text(scene, &option.label);
                        let disabled = option.disabled_if.as_ref();
                        let conditions = option.condition.iter();
                        for condition in conditions.chain(disabled.map(|d| &d.condition)) {
                            self.condition(scene, condition);
                        }
                        self.actions(scene, &option.actions);
                    }
                }
            }
        }
    }

    fn actions(&mut self, scene: &Scene, actions: &[Action]) {
        for action in actions {
            self.directive(scene, &action.directive, *action.span);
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
        for inline in inlines {
            match &inline.kind {
                InlineKind::Var(path) => {
                    self.variable(scene, path, *inline.span);
                    if self.project.manifest.variable_type(path).is_none() {
                        self.undeclared(scene, path, *inline.span);
                    }
                }
                InlineKind::Do(actions) => self.actions(scene, actions),
                InlineKind::Speed(_, children)
                | InlineKind::Size(_, children)
                | InlineKind::Color(_, children)
                | InlineKind::Shake(children)
                | InlineKind::Wave(children) => self.text(scene, children),
                InlineKind::Text(_)
                | InlineKind::Pause(_)
                | InlineKind::NoWait
                | InlineKind::Ruby { .. }
                | InlineKind::Comment(_) => {}
            }
        }
    }

    fn directive(&mut self, scene: &Scene, directive: &Directive, span: Span) {
        let mut asset = |kind, key: &str, description: &Option<String>| {
            self.asset(scene, kind, key, description.clone(), span);
        };
        if let Directive::Bg { transition, .. } | Directive::Cg { transition, .. } = directive
            && let Some(mask) = transition.as_ref().and_then(|t| t.mask.as_ref())
        {
            asset(AssetKind::Mask, AssetKind::Mask.key(mask), &None);
        }
        match directive {
            Directive::Bg {
                key, description, ..
            } => asset(AssetKind::Bg, key, description),
            Directive::Cg {
                key, description, ..
            } => asset(AssetKind::Cg, key, description),
            Directive::Video { key, .. } => asset(AssetKind::Video, key, &None),
            Directive::Bgm { key, .. } => asset(AssetKind::Bgm, key, &None),
            Directive::Bgs { key, .. } => asset(AssetKind::Bgs, key, &None),
            Directive::Se { key, .. } => asset(AssetKind::Se, key, &None),
            Directive::Voice { key, character } => {
                asset(AssetKind::Voice, key, &None);
                if let Some(character) = character {
                    self.character(scene, character, span);
                }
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
            Directive::Jump(target) => {
                let id = target.scene.as_ref().unwrap_or(&scene.id);
                match self.project.scene(id) {
                    None => {
                        let known = self.project.scenes.keys().map(String::as_str);
                        self.unknown(
                            scene,
                            Code::JumpTarget,
                            span,
                            "there is no scene",
                            id,
                            known,
                        );
                    }
                    Some(to) if to.label(&target.label).is_none() => {
                        let what = format!("the scene `{id}` has no label");
                        let known = to.ast.labels.iter().map(|label| label.id.as_str());
                        self.unknown(scene, Code::JumpTarget, span, &what, &target.label, known);
                    }
                    Some(_) => {}
                }
            }
            Directive::Call(call) => self.call(scene, call, span),
            Directive::Fx { effect, .. } => {
                if !EFFECTS.contains(&effect.as_str()) {
                    self.asset(scene, AssetKind::Effect, effect, None, span);
                }
            }
            Directive::Hide {
                character: None, ..
            }
            | Directive::Prop { .. }
            | Directive::Camera { .. }
            | Directive::Stop { .. }
            | Directive::Mode { .. }
            | Directive::Hud { .. }
            | Directive::Wait { .. }
            | Directive::Ending { .. }
            | Directive::Return => {}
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
            match self.project.manifest.variable_type(path) {
                None => self.undeclared(scene, path, span),
                Some(ValueType::List) => {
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

    /// Notes that a line has to do with a variable.
    fn variable(&mut self, scene: &Scene, path: &str, span: Span) {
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
        infer_type(expr, &|path| self.project.manifest.variable_type(path))
    }

    /// The type of `expr`, or a report of what is wrong with it.
    fn typed(&mut self, scene: &Scene, expr: &Expr) -> Option<ValueType> {
        // Every undeclared variable is worth its own report; inference stops at one.
        let mut undeclared = Vec::new();
        expr.visit_vars(&mut |path, span| {
            self.variable(scene, path, span);
            if self.project.manifest.variable_type(path).is_none() {
                undeclared.push((path.to_owned(), span));
            }
        });
        for (path, span) in &undeclared {
            self.undeclared(scene, path, *span);
        }
        if !undeclared.is_empty() {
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
        let declared = self.project.manifest.variable_type(var);
        if declared.is_none() {
            self.undeclared(scene, var, at);
        }
        let (Some(found), Some(declared)) = (self.typed(scene, value), declared) else {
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
            Some(result) if !declared.accepts(result) => {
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
            if let Some(found) = found.filter(|found| !arg.value_type.accepts(*found)) {
                let expected = arg.value_type;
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
            (None, _) => return self.undeclared(scene, var, span),
            (_, None) => format!("`{target}` returns nothing to store in `{var}`"),
            (Some(declared), Some(returned)) if !declared.accepts(returned) => {
                format!("`{var}` is declared {declared}, but `{target}` returns {returned}")
            }
            _ => return,
        };
        self.report(scene, Code::Variable, span, message);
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
            self.uses(AssetKind::Sprite, file);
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
        for key in &choices {
            if let Some(file) = self.project.asset(kind, key) {
                self.uses(kind, file);
            }
        }
        if matches!(kind, AssetKind::Cg | AssetKind::Bgm) {
            self.used.entry(kind).or_default().extend(choices);
        }
        if !found {
            let expected = vec![Project::expected_path(kind, key)];
            self.missing_asset(kind, key, description, expected, use_at(scene, span));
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

fn use_at(scene: &Scene, span: Span) -> AssetUse {
    let (line, col) = scene.line_col(span.start);
    AssetUse {
        file: scene.file.clone(),
        line,
        col,
    }
}
