//! Loading a project.

use std::collections::{BTreeMap, BTreeSet};

use kuroko_script::{
    Code, Diagnostic, LineIndex, LintConfig, SceneAst, Shorthands, Span,
    ast::{DialogueMode, Label},
    lint_scene, parse_scene_with,
};
use thiserror::Error;

use crate::{
    assets::{Frames, PROP_FOLDER, PROP_SUFFIX, read_prop},
    beats::{LabelBeats, label_beats},
    character::{Cast, Character},
    collections::{Collections, read_collections},
    data::DataFile,
    directives::{DIRECTIVES_FILE, DirectiveFields, read_directives},
    extensions::{Extensions, UI_PARTS, UiPart},
    glossary::{GLOSSARY, GlossaryEntry},
    keyframes::{ANIMATION_SUFFIX, ANIMATIONS, Keyframes},
    lore::{LoreEntry, parse_lore},
    manifest::Manifest,
    particles::{PARTICLE_FOLDER, PARTICLE_SUFFIX, Particles},
    source::{ProjectSource, SourceError},
    theme::Theme,
    translation::{TRANSLATIONS, Translation},
};

/// The manifest's file name; a directory holding one is a project.
pub const MANIFEST_FILE: &str = "kuroko.json";
/// The file of the theme.
pub const THEME_FILE: &str = "theme.json";
pub(crate) const EXTENSIONS_FILE: &str = "ui/extensions.json";
pub(crate) const SCENE_SUFFIX: &str = ".scene.md";
pub(crate) const EFFECT_FOLDER: &str = "assets/effects/";
pub(crate) const EFFECT_SUFFIX: &str = ".wgsl";
pub(crate) const TRANSITION_FOLDER: &str = "assets/transitions/";
/// What stands before the source of an effect, on its first line: how strong
/// it is, from 0 to 1. A block of uniforms takes a multiple of 16 bytes on
/// some graphics cards.
pub const EFFECT_UNIFORMS: &str = "struct Uniforms { @size(16) amount: f32 } ";

/// Why there is no project to work with at all.
#[derive(Debug, Error)]
pub enum LoadError {
    /// There is no `kuroko.json`.
    #[error("not a Kuroko project: there is no `kuroko.json`")]
    NotAProject,
    /// `kuroko.json` could not be read.
    #[error(transparent)]
    Source(#[from] SourceError),
    /// `kuroko.json` could not be understood.
    #[error("{0}")]
    Manifest(Box<Diagnostic>),
}

/// One scene file.
#[derive(Debug, Clone)]
pub struct Scene {
    /// The scene's id: its frontmatter's, or the file name.
    pub id: String,
    /// Project-relative path.
    pub file: String,
    /// The file's text.
    pub source: String,
    /// The parsed script.
    pub ast: SceneAst,
    index: LineIndex,
    beats: Vec<LabelBeats>,
}

impl Scene {
    fn new(file: &str, source: String, shorthands: &Shorthands) -> (Self, Vec<Diagnostic>) {
        let parsed = parse_scene_with(file, &source, shorthands);
        let ast = parsed.ast;
        let mut diagnostics = parsed.diagnostics;
        diagnostics.extend(lint_scene(file, &source, &ast, &LintConfig::default()));
        let name = file
            .rsplit('/')
            .next()
            .unwrap_or(file)
            .trim_end_matches(SCENE_SUFFIX);
        let id = ast
            .frontmatter
            .as_ref()
            .and_then(|header| header.id.clone());
        let scene = Self {
            id: id.unwrap_or_else(|| name.to_owned()),
            file: file.to_owned(),
            index: LineIndex::new(&source),
            beats: ast.labels.iter().map(label_beats).collect(),
            source,
            ast,
        };
        (scene, diagnostics)
    }

    /// The title shown in save slots: the frontmatter's, or the id.
    pub fn title(&self) -> &str {
        let header = self.ast.frontmatter.as_ref();
        header
            .and_then(|header| header.title.as_deref())
            .unwrap_or(&self.id)
    }

    /// The mode dialogue starts in.
    pub fn default_mode(&self) -> DialogueMode {
        let header = self.ast.frontmatter.as_ref();
        header
            .and_then(|header| header.default_mode)
            .unwrap_or_default()
    }

    /// The label with this id.
    pub fn label(&self, id: &str) -> Option<&Label> {
        self.ast.labels.iter().find(|label| label.id == id)
    }

    /// The beats of every label, in order.
    pub fn beats(&self) -> &[LabelBeats] {
        &self.beats
    }

    /// The 1-based line and column of a byte offset.
    pub fn line_col(&self, offset: usize) -> (u32, u32) {
        self.index.line_col(&self.source, offset)
    }

    /// The byte offset of a 1-based line and column.
    pub fn offset(&self, line: u32, column: u32) -> usize {
        self.index.offset(&self.source, line, column)
    }

    pub(crate) fn diagnostic(
        &self,
        code: Code,
        span: Span,
        message: impl Into<String>,
    ) -> Diagnostic {
        Diagnostic::new(code, &self.file, &self.source, &self.index, span, message)
    }
}

/// A loaded project.
#[derive(Debug, Clone)]
pub struct Project {
    /// `kuroko.json`.
    pub manifest: Manifest,
    /// `theme.json`.
    pub theme: Theme,
    /// `characters/*.yaml`.
    pub cast: Cast,
    /// `ui/extensions.json`.
    pub extensions: Extensions,
    /// `data/<collection>/*.yaml`, by the name of the collection.
    pub collections: Collections,
    /// `world/*.md`.
    pub lore: Vec<LoreEntry>,
    /// `glossary/*.md`.
    pub glossary: Vec<GlossaryEntry>,
    /// `directives.yaml`.
    pub shorthands: Shorthands,
    /// How an editor asks for their parameters, by directive and parameter.
    pub directive_fields: DirectiveFields,
    pub(crate) scenes: BTreeMap<String, Scene>,
    /// `locales/*.json`, by language.
    pub(crate) translations: BTreeMap<String, Translation>,
    /// `assets/effects/*.wgsl`, by name.
    pub(crate) effects: BTreeMap<String, String>,
    /// `assets/transitions/*.wgsl`, by name.
    pub(crate) transitions: BTreeMap<String, String>,
    /// `assets/particles/*.yaml`, by name.
    pub(crate) particles: BTreeMap<String, Particles>,
    /// `assets/props/*.yaml`, by key.
    pub(crate) props: BTreeMap<String, Frames>,
    /// `animations/*.yaml`, by name.
    pub(crate) animations: BTreeMap<String, Keyframes>,
    pub(crate) files: BTreeSet<String>,
    pub(crate) data: DataFiles,
}

/// The structured files a project was read from, for locating problems.
#[derive(Debug, Clone)]
pub(crate) struct DataFiles {
    pub(crate) manifest: DataFile,
    pub(crate) theme: Option<DataFile>,
    pub(crate) extensions: Option<DataFile>,
    /// The files `ui/extensions.json` names, by path.
    pub(crate) components: BTreeMap<String, DataFile>,
    /// Those of the records, by path.
    pub(crate) records: BTreeMap<String, DataFile>,
    /// By key.
    pub(crate) glossary: BTreeMap<String, DataFile>,
    /// By character id.
    pub(crate) characters: BTreeMap<String, DataFile>,
    /// By language.
    pub(crate) translations: BTreeMap<String, DataFile>,
    /// The files of particles and of props with frames, by path.
    pub(crate) cards: BTreeMap<String, DataFile>,
}

/// A project with what was wrong in the single files.
///
/// Files that could not be read are left out of the project, so that a tool
/// can still show the rest; [`check`](crate::check()) adds what is wrong
/// between files.
#[derive(Debug, Clone)]
pub struct LoadedProject {
    /// The project.
    pub project: Project,
    /// Problems of single files.
    pub diagnostics: Vec<Diagnostic>,
}

impl Project {
    /// Loads the project in `source`.
    pub fn load(source: &dyn ProjectSource) -> Result<LoadedProject, LoadError> {
        let files: BTreeSet<String> = source.files().into_iter().collect();
        if !files.contains(MANIFEST_FILE) {
            return Err(LoadError::NotAProject);
        }
        let mut diagnostics = Vec::new();
        let text = |path: &str, diagnostics: &mut Vec<Diagnostic>| {
            let text = source.read_text(path);
            or_report(text.map_err(|error| unreadable(path, &error)), diagnostics)
        };
        let read = |path: &str, diagnostics: &mut Vec<Diagnostic>| {
            text(path, diagnostics).map(|text| DataFile::new(path, text))
        };

        let manifest_file = DataFile::new(MANIFEST_FILE, source.read_text(MANIFEST_FILE)?);
        let mut manifest: Manifest = manifest_file
            .json()
            .map_err(|diagnostic| LoadError::Manifest(Box::new(diagnostic)))?;
        manifest.validate(&manifest_file, &mut diagnostics);

        let theme_file = files.get(THEME_FILE);
        let theme_file = theme_file.and_then(|path| read(path, &mut diagnostics));
        let theme = theme_file.as_ref().map_or_else(Theme::default, |file| {
            let theme: Theme = or_report(file.json(), &mut diagnostics).unwrap_or_default();
            theme.validate(file, &mut diagnostics);
            theme
        });

        let extensions_file = files.get(EXTENSIONS_FILE);
        let extensions_file = extensions_file.and_then(|path| read(path, &mut diagnostics));
        let (extensions, components) = extensions_file
            .as_ref()
            .map(|file| Extensions::read(file, &files, &read, &mut diagnostics))
            .unwrap_or_default();
        let (collections, records) = extensions_file
            .as_ref()
            .map(|file| {
                let calls = (&extensions.calls, file, &components);
                read_collections(calls, &files, &read, &mut diagnostics)
            })
            .unwrap_or_default();

        let mut cast = Cast::default();
        let mut characters = BTreeMap::new();
        for path in matching(&files, "characters/", ".yaml") {
            let Some(file) = read(path, &mut diagnostics) else {
                continue;
            };
            let Some(character) = or_report(file.yaml::<Character>(), &mut diagnostics) else {
                continue;
            };
            character.validate(&file, &mut diagnostics);
            let id = character.id.clone();
            if characters.contains_key(&id) {
                let message = format!("another file already defines the character `{id}`");
                diagnostics.push(file.at_key(Code::Syntax, "id", message));
                continue;
            }
            for (name, owner) in cast.insert(character) {
                let message = format!("`{name}` already means the character `{owner}`");
                diagnostics.push(file.at_key(Code::Syntax, &name, message));
            }
            characters.insert(id, file);
        }

        let mut lore = Vec::new();
        for path in matching(&files, "world/", ".md") {
            if let Some(text) = text(path, &mut diagnostics) {
                lore.push(parse_lore(path, text, &mut diagnostics));
            }
        }

        let mut glossary = Vec::new();
        let mut glossary_files = BTreeMap::new();
        for path in matching(&files, GLOSSARY, ".md") {
            if let Some(file) = read(path, &mut diagnostics) {
                let entry = GlossaryEntry::read(path, &file.text, &mut diagnostics);
                glossary_files.insert(entry.key.clone(), file);
                glossary.push(entry);
            }
        }

        let directives = files.get(DIRECTIVES_FILE);
        let directives = directives.and_then(|path| read(path, &mut diagnostics));
        let (shorthands, directive_fields) = directives
            .map(|file| read_directives(&file, &mut diagnostics))
            .unwrap_or_default();

        let mut translations = BTreeMap::new();
        let mut translation_files = BTreeMap::new();
        for path in matching(&files, TRANSLATIONS, ".json") {
            let Some(file) = read(path, &mut diagnostics) else {
                continue;
            };
            let Some(translation) = or_report(file.json::<Translation>(), &mut diagnostics) else {
                continue;
            };
            if let Err(wrong) = translation.belongs_in(&file) {
                diagnostics.push(*wrong);
                continue;
            }
            let language = translation.language.clone();
            translation_files.insert(language.clone(), file);
            translations.insert(language, translation);
        }

        let mut programs = |folder: &str| {
            let mut programs = BTreeMap::new();
            for path in matching(&files, folder, EFFECT_SUFFIX) {
                if let Some(text) = text(path, &mut diagnostics) {
                    programs.insert(name_of(path, folder, EFFECT_SUFFIX), text);
                }
            }
            programs
        };
        let effects = programs(EFFECT_FOLDER);
        let transitions = programs(TRANSITION_FOLDER);

        let mut animations = BTreeMap::new();
        for path in matching(&files, ANIMATIONS, ANIMATION_SUFFIX) {
            if let Some(file) = read(path, &mut diagnostics)
                && let Some(animation) = Keyframes::read(&file, &mut diagnostics)
            {
                animations.insert(name_of(path, ANIMATIONS, ANIMATION_SUFFIX), animation);
            }
        }
        let mut cards = BTreeMap::new();
        let mut particles = BTreeMap::new();
        for path in matching(&files, PARTICLE_FOLDER, PARTICLE_SUFFIX) {
            if let Some(file) = read(path, &mut diagnostics)
                && let Some(read) = Particles::read(&file, &mut diagnostics)
            {
                particles.insert(name_of(path, PARTICLE_FOLDER, PARTICLE_SUFFIX), read);
                cards.insert(path.to_owned(), file);
            }
        }
        let mut props = BTreeMap::new();
        for path in matching(&files, PROP_FOLDER, PROP_SUFFIX) {
            if let Some(file) = read(path, &mut diagnostics)
                && let Some(frames) = read_prop(&file, &mut diagnostics)
            {
                props.insert(name_of(path, PROP_FOLDER, PROP_SUFFIX), frames);
                cards.insert(path.to_owned(), file);
            }
        }

        let mut scenes: BTreeMap<String, Scene> = BTreeMap::new();
        for path in matching(&files, "scenes/", SCENE_SUFFIX) {
            let Some(text) = text(path, &mut diagnostics) else {
                continue;
            };
            let (scene, problems) = Scene::new(path, text, &shorthands);
            diagnostics.extend(problems);
            if let Some(other) = scenes.get(&scene.id) {
                let message = format!("`{}` already defines the scene `{}`", other.file, scene.id);
                let header = scene.ast.frontmatter.as_ref();
                let span = header.map(|header| *header.span).unwrap_or_default();
                diagnostics.push(scene.diagnostic(Code::Syntax, span, message));
                continue;
            }
            scenes.insert(scene.id.clone(), scene);
        }

        let data = DataFiles {
            manifest: manifest_file,
            theme: theme_file,
            extensions: extensions_file,
            components,
            records,
            glossary: glossary_files,
            characters,
            translations: translation_files,
            cards,
        };
        let project = Self {
            manifest,
            theme,
            cast,
            extensions,
            collections,
            lore,
            glossary,
            shorthands,
            directive_fields,
            scenes,
            translations,
            effects,
            transitions,
            particles,
            props,
            animations,
            files,
            data,
        };
        Ok(LoadedProject {
            project,
            diagnostics,
        })
    }

    /// The scene with this id.
    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.get(id)
    }

    /// The scene in this project-relative file.
    pub fn scene_in(&self, file: &str) -> Option<&Scene> {
        self.scenes.values().find(|scene| scene.file == file)
    }

    /// Every scene, by id.
    pub fn scenes(&self) -> impl Iterator<Item = &Scene> {
        self.scenes.values()
    }

    /// The screen effects the project brings itself, by name, each with what
    /// its file says.
    pub fn effects(&self) -> impl Iterator<Item = (&str, &str)> {
        let effects = self.effects.iter();
        effects.map(|(name, source)| (name.as_str(), source.as_str()))
    }

    /// The same as programs for a renderer.
    pub fn effect_programs(&self) -> BTreeMap<String, String> {
        let program = |(name, source): (&str, &str)| {
            let program = format!("{EFFECT_UNIFORMS}{source}");
            (name.to_owned(), program)
        };
        self.effects().map(program).collect()
    }

    /// The transitions the project brings itself, by name: programs that mix
    /// `sample_from(uv)` and `sample_to(uv)` by `nsh.progress`.
    pub fn transitions(&self) -> &BTreeMap<String, String> {
        &self.transitions
    }

    /// What falls and floats over the stage, by name: what every game has, and
    /// what the project brings itself. Pictures that do not exist are left out.
    pub fn particles(&self) -> BTreeMap<String, Particles> {
        let presets = Particles::PRESETS.iter().filter_map(|name| {
            let preset = Particles::preset(name)?;
            Some(((*name).to_owned(), preset))
        });
        let own = self.particles.iter().map(|(name, own)| {
            let mut own = own.clone();
            own.pictures.retain(|picture| self.files.contains(picture));
            (name.clone(), own)
        });
        presets.chain(own).collect()
    }

    /// Whether `name` falls and floats over the stage.
    pub fn is_particles(&self, name: &str) -> bool {
        Particles::PRESETS.contains(&name) || self.particles.contains_key(name)
    }

    /// The project's animations, by name.
    pub fn animations(&self) -> &BTreeMap<String, Keyframes> {
        &self.animations
    }

    /// Something about the card of the character `id`, at the first mention of
    /// `key` in it.
    pub fn about_card(
        &self,
        id: &str,
        key: &str,
        code: Code,
        message: impl Into<String>,
    ) -> Option<Diagnostic> {
        let card = self.data.characters.get(id)?;
        Some(card.at_key(code, key, message))
    }

    /// The parts of the player the project brings itself.
    pub fn ui_parts(&self) -> impl Iterator<Item = &'static UiPart> + '_ {
        UI_PARTS
            .iter()
            .filter(|part| self.files.contains(part.file))
    }

    /// Whether the project replaces the built-in HUD with `ui/HudOverlay.tsx`.
    pub fn has_custom_hud(&self) -> bool {
        self.ui_parts().any(|part| part.name == "hud")
    }

    /// Whether the project has its own TSX.
    pub fn has_custom_ui(&self) -> bool {
        self.files.iter().any(|file| {
            file.starts_with("ui/") && (file.ends_with(".tsx") || file.ends_with(".ts"))
        })
    }
}

/// What the file `path` of a folder is called without its ending.
fn name_of(path: &str, folder: &str, suffix: &str) -> String {
    path[folder.len()..path.len() - suffix.len()].to_owned()
}

fn matching<'a>(
    files: &'a BTreeSet<String>,
    directory: &'a str,
    suffix: &'a str,
) -> impl Iterator<Item = &'a str> {
    files
        .iter()
        .map(String::as_str)
        .filter(move |file| file.starts_with(directory) && file.ends_with(suffix))
}

fn or_report<T>(result: Result<T, Diagnostic>, diagnostics: &mut Vec<Diagnostic>) -> Option<T> {
    result
        .map_err(|diagnostic| diagnostics.push(diagnostic))
        .ok()
}

/// What keeps a file from being read.
fn unreadable(path: &str, error: &SourceError) -> Diagnostic {
    let (line, message, help) = match error {
        SourceError::NotText { line, .. } => (
            *line,
            "the file is not UTF-8 text".to_owned(),
            Some("save it as UTF-8 in the program it was written with".to_owned()),
        ),
        _ => (1, error.to_string(), None),
    };
    Diagnostic {
        code: Code::Syntax,
        severity: Code::Syntax.severity(),
        message,
        file: path.to_owned(),
        line,
        col: 1,
        span: Span::default(),
        help,
    }
}
