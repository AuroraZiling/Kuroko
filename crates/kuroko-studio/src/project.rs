//! The classes and functions TSX works with a game through.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

use kuroko_project::{
    AssetKind, BeatAnchor, Dress, Keyframes, LANGUAGES, Layer, PRESETS, Progress, Project,
    ProjectBundle, Theme, Translation, VoiceLine, language_name, translation_file,
};
use kuroko_runtime::{Game, KurokoSession, Player, RemoteCommand};
use kuroko_script::Shorthands;
use kuroko_stage_gpu::StageExtras;
use kuroko_tools::{
    cache, change,
    exchange::{self, Format},
    files, import,
    init::{self, Template},
    layers::{self, Look, Naming},
    live::Place,
    models,
    player::Target,
    voices::{self, Wanted},
};
use kuroko_vm::{StageSnapshot, Story};
use nsh_core::{JsonValue, prelude::*};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::json;
use tokio::sync::mpsc;

use crate::{
    agent::{self, Line},
    calls,
    capture::{self, Part},
    card, complete,
    condition::{self, Condition},
    cover,
    document::{Doc, Placed},
    editor, find,
    flow::{self, Flow, Moved},
    manuscript, pictures,
    playtest::{Playtest, Said},
    records,
    sample::Sample,
    search::{INDEX, Index},
    snapshot, stage,
    step::{Before, Step},
    text::{Lines, Position},
    uses, variables,
    watch::Watch,
    workspace::{Keep, Workspace, WorkspaceError},
};

/// An open game: its files, the edits that are not saved yet, and what they
/// say.
#[class]
pub struct StudioProject {
    workspace: Workspace,
    index: Option<Index>,
    /// Whether the index is behind the files.
    stale: bool,
    watch: Option<Watch>,
    /// Where agents ask about the window.
    line: Option<Line>,
    /// What was done to several files at once, by the number of each.
    steps: BTreeMap<u32, Step>,
    /// The step that nobody has asked for yet.
    last: Option<u32>,
}

#[class]
impl StudioProject {
    /// Opens the game in `folder`.
    pub fn open(folder: String) -> Result<StudioProject, String> {
        let workspace = Workspace::open(Path::new(&folder)).map_err(message)?;
        Ok(StudioProject {
            workspace,
            index: None,
            stale: true,
            watch: None,
            line: None,
            steps: BTreeMap::new(),
            last: None,
        })
    }

    /// Starts a game in the new or empty `folder`: with the finished story of
    /// the starter game, or with one empty scene.
    pub fn create(folder: String, title: String, starter: bool) -> Result<(), String> {
        let template = match starter {
            true => Template::Starter,
            false => Template::Empty,
        };
        init::run(Path::new(&folder), template, Some(title), None)
            .map(|_| ())
            .map_err(chain)
    }

    /// The cover of the game in `folder`, which need not be open; `null` when
    /// there is no game.
    pub async fn cover(folder: String) -> Result<JsonValue, String> {
        let cover = blocking(move || cover::of(Path::new(&folder)));
        Ok(json(&cover.await.map_err(message)?))
    }

    /// Every built-in theme with its values.
    pub fn presets() -> JsonValue {
        let themes = PRESETS.map(|preset| {
            let theme = Theme {
                preset: Some(preset.to_owned()),
                ..Theme::default()
            };
            theme.resolve()
        });
        json(&themes)
    }

    /// What games can be exported for: with a release of Kuroko every system,
    /// from its source the web and the system of this computer.
    pub fn targets() -> Vec<String> {
        let targets = kuroko_tools::player::offered().into_iter();
        targets.map(|target| target.name().to_owned()).collect()
    }

    /// Everything the panels show.
    pub fn snapshot(&self) -> JsonValue {
        json(&snapshot::of(&self.workspace))
    }

    // Files

    /// The text of a file as it is being edited, with `\n` line endings.
    pub fn text(&self, file: String) -> Option<String> {
        self.workspace.text(&file).map(str::to_owned)
    }

    /// Which version of another program the text of a file comes from, for
    /// `edit`.
    pub fn version(&self, file: String) -> Option<u32> {
        self.workspace.version(&file)
    }

    /// The files with edits of a Studio that ended without closing the game: they
    /// are unsaved edits again.
    pub fn restored(&self) -> Vec<String> {
        self.workspace.restored().to_vec()
    }

    /// Changes a file without saving it; whether anything changed. The text was
    /// written on top of `version`: when another program's came in since, the
    /// file becomes a conflict.
    pub fn edit(&mut self, file: String, version: u32, text: String) -> Result<bool, String> {
        let changed = self.workspace.edit_from(&file, version, &text);
        let changed = changed.map_err(message)?;
        self.stale |= changed;
        Ok(changed)
    }

    /// Saves the unsaved edits of `file`, or of every file: which were saved,
    /// which another program changed meanwhile, and what went wrong.
    pub fn save(&mut self, file: Option<String>) -> JsonValue {
        let files = match file {
            Some(file) => vec![file],
            None => self.workspace.unsaved().map(str::to_owned).collect(),
        };
        let (mut saved, mut conflicts, mut errors) = (Vec::new(), Vec::new(), Vec::new());
        for file in files {
            match self.workspace.save(&file) {
                Ok(()) => saved.push(file),
                Err(WorkspaceError::Conflict(_)) => conflicts.push(file),
                Err(error) => errors.push(error.to_string()),
            }
        }
        json!({ "saved": saved, "conflicts": conflicts, "errors": errors })
    }

    /// The version on disk of a file in conflict and that with the unsaved
    /// edits: `Compared` of the workspace, or `null` when there is nothing to
    /// decide any more.
    pub fn compare(&mut self, file: String) -> Result<JsonValue, String> {
        self.stale = true;
        self.workspace
            .compare(&file)
            .map(|compared| json(&compared))
            .map_err(message)
    }

    /// What is there now, for whoever compares: when it is not what `compare`
    /// or `compare_kept` saw, there is another version.
    pub fn seen(&self, file: String, copy: Option<String>) -> Result<String, String> {
        self.workspace.seen(&file, copy.as_deref()).map_err(message)
    }

    /// Settles a conflict as `compare` saw it: keeps the edits (`mine`) or the
    /// version on disk. `{ moved, kept }`: nothing is done when there is another
    /// version by now, and otherwise `kept` is where the one that lost is.
    /// `last_step` has it afterwards.
    pub fn resolve(&mut self, file: String, mine: bool, seen: String) -> Result<JsonValue, String> {
        let keep = if mine { Keep::Mine } else { Keep::Disk };
        self.stale = true;
        let settled = match self.workspace.resolve(&file, keep, &seen) {
            Ok(settled) => settled,
            Err(WorkspaceError::Moved(_)) => return Ok(moved()),
            Err(error) => return Err(message(error)),
        };
        let (before, after) = (settled.before, settled.after);
        self.remember(Step::chosen(self.workspace.root(), file, before, after));
        Ok(json!({ "moved": false, "kept": settled.kept }))
    }

    /// The versions of files in `.cache/recovered`, the latest first: `Kept` of
    /// the workspace.
    pub fn kept_versions(&self) -> JsonValue {
        json(&self.workspace.kept_versions())
    }

    /// A file as it is now, and the version `copy` of it that was kept:
    /// `Compared` of the workspace.
    pub fn compare_kept(&self, copy: String, file: String) -> Result<JsonValue, String> {
        let compared = self.workspace.compare_kept(&copy, &file);
        Ok(json(&compared.map_err(message)?))
    }

    /// Puts the version `copy` of a file back into its place, as `compare_kept`
    /// saw both. `{ moved, kept }` as `resolve` has it.
    pub fn restore(
        &mut self,
        copy: String,
        file: String,
        seen: String,
    ) -> Result<JsonValue, String> {
        let seen = match self.workspace.make_way(&copy, &file, &seen) {
            Ok(seen) => seen,
            Err(WorkspaceError::Moved(_)) => return Ok(moved()),
            Err(error) => return Err(message(error)),
        };
        let mut late = false;
        let kept = self.whole(|this| {
            let kept = this.workspace.put_back(&copy, &file, &seen);
            late = matches!(kept, Err(WorkspaceError::Moved(_)));
            kept.map_err(message)
        });
        match late {
            true => Ok(moved()),
            false => Ok(json!({ "moved": false, "kept": kept? })),
        }
    }

    /// Takes a file out of the game. It stays in `.cache/recovered`.
    pub fn remove(&mut self, file: String) -> Result<(), String> {
        self.stale = true;
        self.workspace.remove(&file).map_err(message)
    }

    /// Reads the disk again now; what changed.
    pub fn sync(&mut self) -> Result<JsonValue, String> {
        let changes = self.workspace.sync().map_err(message)?;
        self.stale |= !changes.is_empty();
        Ok(json(&changes))
    }

    /// Calls `changed` with what other programs did to the files, until
    /// `close`.
    pub async fn follow(this: Instance<Self>, changed: Callback<JsonValue>) -> Result<(), String> {
        let (heard, mut news) = mpsc::unbounded_channel();
        let root = this.with(|project| project.workspace.root().to_owned());
        let watch = Watch::new(&root, move || {
            let _ = heard.send(());
        });
        let watch = watch.map_err(message)?;
        this.with_mut(|project| project.watch = Some(watch));
        while news.recv().await.is_some() {
            let changes = this.with_mut(|project| {
                let changes = project.workspace.sync().ok()?;
                project.stale |= !changes.is_empty();
                (!changes.is_empty()).then_some(changes)
            });
            if let Some(changes) = changes {
                changed.post(json(&changes));
            }
        }
        Ok(())
    }

    /// Ends `follow`, and gives up the edits that are still not saved. They stay
    /// in `.cache/recovered`.
    pub fn close(&mut self) {
        self.workspace.close();
        self.watch = None;
        self.line = None;
        // An open index keeps the folder of the game from being moved.
        self.index = None;
        self.stale = true;
    }

    // The story map

    /// The story map: `Flow` of `flow.rs`. The scenes in the files `folded`
    /// are one card each.
    pub fn flow(&self, folded: Vec<String>) -> JsonValue {
        let workspace = &self.workspace;
        let moved = workspace.cache().map(|folder| flow::moved(&folder));
        let moved = moved.unwrap_or_default();
        let folded = folded.into_iter().collect();
        json(&Flow::new(
            workspace.project(),
            workspace.report(),
            moved,
            &folded,
        ))
    }

    /// Keeps where the author put parts of the story map: `moved` of
    /// `flow`, with what changed.
    pub fn arrange(&self, moved: JsonValue) -> Result<(), String> {
        let moved: Moved = parse(moved)?;
        let folder = self.workspace.cache().map_err(message)?;
        flow::keep(&folder, moved).map_err(message)
    }

    /// What players find in the gallery: each event picture, and each piece of
    /// music in its place, with what the music room leaves out.
    pub fn gallery(&self) -> JsonValue {
        let story = Story::new(self.workspace.project().clone());
        json(&json!({ "pictures": story.gallery(), "music": story.pieces() }))
    }

    // Agents

    /// Calls `asked` with what agents ask about this window, until `close`.
    /// Each question has an `id` and gets its `answer`.
    pub async fn attend(this: Instance<Self>, asked: Callback<JsonValue>) -> Result<(), String> {
        let (say, mut questions) = mpsc::unbounded_channel();
        let root = this.with(|project| project.workspace.root().to_owned());
        let line = Line::open(&root, move |question| {
            let _ = say.send(question);
        });
        let line = line.map_err(message)?;
        this.with_mut(|project| project.line = Some(line));
        while let Some(question) = questions.recv().await {
            asked.post(json(&question));
        }
        Ok(())
    }

    /// Answers the question `id` with `value`, or with why there is none.
    pub fn answer(&self, id: u32, value: JsonValue, problem: Option<String>) {
        if let Some(line) = &self.line {
            line.answer(id, problem.map_or(Ok(value), Err));
        }
    }

    /// Where an agent means: `{ file, at }`.
    pub fn find_place(&self, place: JsonValue) -> Result<JsonValue, String> {
        let place: Place = parse(place)?;
        let (file, at) = agent::find(self.workspace.project(), &place)?;
        Ok(json!({ "file": file, "at": at }))
    }

    /// What is at a place of a scene, for agents; `null` in other files.
    pub fn describe_place(&self, file: String, line: u32, column: u32) -> JsonValue {
        let at = Position {
            line: line as usize,
            column: column as usize,
        };
        agent::describe(self.workspace.project(), &file, at)
    }

    /// Writes a picture of the window into the game's cache, or of a part of
    /// it: `{ file, width, height }`.
    pub async fn capture(
        this: Instance<Self>,
        part: Option<JsonValue>,
    ) -> Result<JsonValue, String> {
        let part: Option<Part> = part.filter(|part| !part.is_null()).map(parse).transpose()?;
        let to = this.with(StudioProject::picture)?;
        let taken = blocking(move || capture::window(part, &to)).await;
        captured(taken.map_err(message)??)
    }

    /// Draws the stage of `snapshot` into the game's cache, at most `width`
    /// pixels wide: `{ file, width, height }`. It needs no window for it.
    pub async fn draw_stage(
        this: Instance<Self>,
        snapshot: JsonValue,
        width: u32,
    ) -> Result<JsonValue, String> {
        let snapshot: StageSnapshot = parse(snapshot)?;
        let to = this.with(StudioProject::picture)?;
        let (root, extras) = this.with(|project| {
            let workspace = &project.workspace;
            (
                workspace.root().to_owned(),
                StageExtras::of(workspace.project()),
            )
        });
        let width = width.min(snapshot.width);
        let drawn = blocking(move || capture::stage(&root, extras, snapshot, width, &to)).await;
        captured(drawn.map_err(message)??)
    }

    // New files and single values, saved as they are made

    /// Adds a scene and returns its file.
    pub fn add_scene(&mut self, title: String) -> Result<String, String> {
        let id = self.free_name(&title, "scene", |id| format!("scenes/{id}.scene.md"));
        self.add(
            format!("scenes/{id}.scene.md"),
            &change::new_scene(&id, title.trim()),
        )
    }

    /// Adds a character and returns their id.
    pub fn add_character(&mut self, name: String, color: String) -> Result<String, String> {
        let id = self.free_name(&name, "character", |id| format!("characters/{id}.yaml"));
        let card = change::new_character(&id, name.trim(), &color);
        self.add(format!("characters/{id}.yaml"), &card)?;
        Ok(id)
    }

    /// Adds a page to the lorebook and returns its file.
    pub fn add_page(&mut self, title: String) -> Result<String, String> {
        let id = self.free_name(&title, "page", |id| format!("world/{id}.md"));
        self.add(format!("world/{id}.md"), &change::new_page(title.trim()))
    }

    /// Adds an entry to the glossary for the word `title` and returns its file.
    pub fn add_entry(&mut self, title: String) -> Result<String, String> {
        let id = self.free_name(&title, "word", |id| format!("glossary/{id}.md"));
        self.add(
            format!("glossary/{id}.md"),
            &change::new_entry(title.trim()),
        )
    }

    /// Adds an animation and returns its name.
    pub fn add_animation(&mut self, title: String) -> Result<String, String> {
        let file = |id: &str| format!("animations/{id}.yaml");
        let id = self.free_name(&title, "movement", file);
        self.add(file(&id), change::NEW_ANIMATION)?;
        Ok(id)
    }

    /// Makes the animation `name` be `keyframes`, as [`Self::snapshot`] has
    /// them.
    pub fn set_animation(&mut self, name: String, keyframes: JsonValue) -> Result<(), String> {
        let wanted: Keyframes = serde_json::from_value(keyframes).map_err(message)?;
        let file = format!("animations/{name}.yaml");
        let text = self.workspace.text(&file);
        let text = text.ok_or_else(|| format!("the game has no file `{file}`"))?;
        let text = change::animation(text, &wanted)?;
        self.stale = true;
        self.workspace.put(&file, &text).map_err(message)
    }

    /// Takes a text of the writer's into the lorebook and returns its file.
    pub fn import_page(&mut self, from: String) -> Result<String, String> {
        let from = Path::new(&from);
        let text = import::text(from).map_err(chain)?;
        let id = self.free_name(&import::key_of(from), "page", |id| format!("world/{id}.md"));
        self.add(format!("world/{id}.md"), &text)
    }

    /// Sets a value of a character's card, or takes it out with `null`.
    pub fn set_character(
        &mut self,
        id: String,
        path: Vec<String>,
        value: JsonValue,
    ) -> Result<(), String> {
        self.set(
            format!("characters/{id}.yaml"),
            &path,
            &value,
            change::character,
        )
    }

    /// Sets a value of `kuroko.json`, or takes it out with `null`.
    pub fn set_manifest(&mut self, path: Vec<String>, value: JsonValue) -> Result<(), String> {
        self.set("kuroko.json".to_owned(), &path, &value, change::manifest)
    }

    /// Sets a value of `theme.json`, or takes it out with `null`.
    pub fn set_theme(&mut self, path: Vec<String>, value: JsonValue) -> Result<(), String> {
        let file = "theme.json";
        if self.workspace.text(file).is_none() {
            self.workspace.create(file, "{}\n").map_err(message)?;
        }
        self.set(file.to_owned(), &path, &value, change::theme)
    }

    /// Sets several values of `theme.json` or `kuroko.json` in one go: `values`
    /// has `[path, value]` for each, and `null` takes one out. What else the
    /// file says stays as it is.
    pub fn set_values(&mut self, file: String, values: JsonValue) -> Result<(), String> {
        let change = match file.as_str() {
            "theme.json" => change::theme,
            "kuroko.json" => change::manifest,
            _ => return Err(format!("`{file}` has no values to set")),
        };
        if file == "theme.json" && self.workspace.text(&file).is_none() {
            self.workspace.create(&file, "{}\n").map_err(message)?;
        }
        let text = self.workspace.text(&file);
        let mut text = text
            .ok_or_else(|| format!("the game has no file `{file}`"))?
            .to_owned();
        let values: Vec<(Vec<String>, JsonValue)> = parse(values)?;
        for (path, value) in &values {
            let path: Vec<_> = path.iter().map(String::as_str).collect();
            text = change(&text, &path, (!value.is_null()).then_some(value))?;
        }
        self.stale = true;
        self.workspace.put(&file, &text).map_err(message)
    }

    /// Copies files into the game's assets, each as `{key, from, over}`: all of
    /// them, or none. One that is there already is only replaced by a file that
    /// says so with `over`. Returns their places in the game.
    pub fn take_in(&mut self, kind: String, files: JsonValue) -> Result<Vec<String>, String> {
        let kind = asset_kind(&kind)?;
        let files: Vec<Arriving> = parse(files)?;
        self.sync()?;
        let project = self.workspace.project();
        // Where it goes, whatever else could have the name: a key can be the whole path too, and any format is found.
        let place = |key: &str| {
            let place = Project::expected_path(kind, key).to_lowercase();
            place
                .rsplit_once('.')
                .map_or(place.clone(), |(stem, _)| stem.to_owned())
        };
        let known = project
            .asset_files()
            .filter_map(|file| file.rsplit_once('.'));
        let known =
            known.filter(|(_, format)| kind.extensions().contains(&&*format.to_lowercase()));
        let mut there: BTreeSet<String> = known.map(|(stem, _)| stem.to_lowercase()).collect();
        for Arriving { key, over, was, .. } in &files {
            if key.is_empty() {
                return Err("a file has no name to go by".to_owned());
            }
            if let Some(was) = was
                && self.stamp_of(kind, key).as_ref() != Some(was)
            {
                return Err(format!("`{key}` was changed meanwhile"));
            }
            // A disk may take two of them for one.
            if !there.insert(place(key)) && !over {
                return Err(format!("there is a `{key}` already"));
            }
        }
        self.whole(|this| {
            let root = this.workspace.root();
            let files = files.iter().map(|Arriving { key, from, .. }| {
                import::import(root, kind, key, Path::new(from)).map_err(chain)
            });
            files.collect()
        })
    }

    /// Which version of an asset is there: another string once its file is
    /// another one. `null` without a file.
    pub fn asset_version(&self, kind: String, key: String) -> Result<Option<String>, String> {
        Ok(self.stamp_of(asset_kind(&kind)?, &key))
    }

    /// Takes the files of assets, each `{kind, key}`, out of the game: all of
    /// them, or none. How many had one.
    pub fn remove_assets(&mut self, assets: JsonValue) -> Result<u32, String> {
        #[derive(serde::Deserialize)]
        struct Named {
            kind: String,
            key: String,
        }
        let assets: Vec<Named> = parse(assets)?;
        self.whole(|this| {
            let mut gone = 0;
            for Named { kind, key } in assets {
                let kind = asset_kind(&kind)?;
                let kept = import::take_away(this.workspace.root(), kind, &key).map_err(chain)?;
                gone += u32::from(kept.is_some());
            }
            Ok(gone)
        })
    }

    /// Every place that comes to an asset, saved or not: `{files, places,
    /// unsure}`. An expression is `sprite` with `character/expression`.
    pub fn asset_uses(&self, kind: String, key: String) -> Result<JsonValue, String> {
        Ok(json(&uses::of(&self.workspace, asset_kind(&kind)?, &key)))
    }

    /// Gives an asset another name, in every place that has its name too: all
    /// of them, or none. What finds it another way, as a line its voice, does
    /// not find it any more.
    pub fn rename_asset(&mut self, kind: String, key: String, to: String) -> Result<(), String> {
        let kind = asset_kind(&kind)?;
        self.sync()?;
        self.whole(|this| uses::rename(&mut this.workspace, kind, &key, &to))
    }

    /// Every place that has to do with a variable: `{ places: [{ file, line,
    /// words, writes, clear }], files, unsure }`. `clear`: its name can be told
    /// there from the other words.
    pub fn variable_uses(&self, path: String) -> JsonValue {
        json(&variables::of(&self.workspace, &path))
    }

    /// Declares the variable `from` as `to`, and writes that name wherever it is
    /// clear that the variable is meant. The places that still have the old one.
    pub fn rename_variable(
        &mut self,
        from: String,
        to: String,
        declared: JsonValue,
    ) -> Result<JsonValue, String> {
        self.sync()?;
        let left =
            self.whole(|this| variables::rename(&mut this.workspace, &from, &to, &declared))?;
        Ok(json(&left))
    }

    /// Takes a variable out of what the story declares. The places that name it
    /// stay as they are.
    pub fn remove_variable(&mut self, path: String) -> Result<(), String> {
        self.sync()?;
        self.whole(|this| variables::remove(&mut this.workspace, &path))
    }

    /// Every place that has to do with a record of a collection: `{ places: [{
    /// by, file, line, words }], whole }`. Those in `whole` can come to any
    /// record of it.
    pub fn record_uses(&self, collection: String, id: String) -> JsonValue {
        json(&records::of(&self.workspace, &collection, &id))
    }

    /// An id for a new record that is called `title`.
    pub fn suggest_record(&self, collection: String, title: String) -> String {
        records::suggest(&self.workspace, &collection, &title)
    }

    /// Adds a record with these values, by field; its file.
    pub fn add_record(
        &mut self,
        collection: String,
        id: String,
        values: JsonValue,
    ) -> Result<String, String> {
        self.sync()?;
        let values = parse(values)?;
        self.whole(|this| records::add(&mut this.workspace, &collection, &id, &values))
    }

    /// Sets what a record says in one field; `null` takes it out.
    pub fn set_record(
        &mut self,
        collection: String,
        id: String,
        field: String,
        value: JsonValue,
    ) -> Result<(), String> {
        self.sync()?;
        let value = (!value.is_null()).then_some(&value);
        self.whole(|this| records::set(&mut this.workspace, &collection, &id, &field, value))
    }

    /// Gives a record another id, wherever it is named.
    pub fn rename_record(
        &mut self,
        collection: String,
        id: String,
        to: String,
    ) -> Result<(), String> {
        self.sync()?;
        self.whole(|this| records::rename(&mut this.workspace, &collection, &id, &to))
    }

    /// Has the records of a collection come in this order.
    pub fn arrange_records(&mut self, collection: String, ids: Vec<String>) -> Result<(), String> {
        self.sync()?;
        self.whole(|this| records::arrange(&mut this.workspace, &collection, &ids))
    }

    /// Takes a record out of the game. The places that name it stay as they are.
    pub fn remove_record(&mut self, collection: String, id: String) -> Result<(), String> {
        self.sync()?;
        self.whole(|this| records::remove(&mut this.workspace, &collection, &id))
    }

    /// Declares a variable of the story, with what it starts as.
    pub fn declare_variable(
        &mut self,
        name: String,
        kind: String,
        first: JsonValue,
    ) -> Result<(), String> {
        self.sync()?;
        let declared =
            serde_json::json!([[["variables", name], { "type": kind, "default": first }]]);
        self.whole(|this| this.set_values("kuroko.json".to_owned(), declared))
    }

    /// Declares what a call can answer: `[{ value, name }]`, the usual first.
    pub fn set_answers(&mut self, target: String, answers: JsonValue) -> Result<(), String> {
        self.sync()?;
        let answers: Vec<calls::Answer> = parse(answers)?;
        self.whole(|this| calls::set_answers(&mut this.workspace, &target, &answers))
    }

    /// Whether a condition holds with these values of variables, by their paths;
    /// `null` where that cannot be told.
    pub fn holds(&self, condition: String, values: JsonValue) -> Result<Option<bool>, String> {
        let project = self.workspace.project();
        Ok(variables::holds(project, &condition, &parse(values)?))
    }

    /// A text that was written elsewhere, as it could go into the scene `file`:
    /// `{ pieces, names, lines, taken }`. `each` says whether every line is a
    /// paragraph, and `own` are the ids of lines that it takes the place of.
    pub fn manuscript(
        &self,
        file: String,
        text: String,
        each: Option<bool>,
        own: Vec<String>,
    ) -> JsonValue {
        let around = manuscript::around(self.workspace.project(), &file, &own);
        json(&manuscript::read(&text, each, &around))
    }

    /// The frozen ids that the scenes besides `file` have.
    pub fn other_ids(&self, file: String) -> Vec<String> {
        let scenes = self.workspace.project().scenes();
        manuscript::ids(scenes.filter(|scene| scene.file != file)).collect()
    }

    /// Adds characters, each as `{ name, color }`: all of them, or none. Their
    /// ids, in the same order.
    pub fn add_cast(&mut self, people: JsonValue) -> Result<Vec<String>, String> {
        let people: Vec<Newcomer> = parse(people)?;
        self.whole(|this| {
            let people = people.into_iter();
            people
                .map(|Newcomer { name, color }| this.add_character(name, color))
                .collect()
        })
    }

    /// Gives a character an expression that is still to be drawn. One they have
    /// already stays what it is, also when it is only written differently.
    pub fn add_expression(
        &mut self,
        id: String,
        expression: String,
        placeholder: String,
    ) -> Result<(), String> {
        self.free_expressions(&id, [expression.as_str()])?;
        let path = vec!["expressions".to_owned(), expression];
        self.set_character(id, path, json!({ "placeholder": placeholder }))
    }

    /// Copies pictures in as expressions of a character, as `take_in` does: the
    /// ones they show in this outfit and this pose, by default the first of
    /// each. One with a `layer` is the picture of that layer.
    pub fn take_in_expressions(
        &mut self,
        id: String,
        files: JsonValue,
        outfit: Option<String>,
        pose: Option<String>,
    ) -> Result<(), String> {
        let files: Vec<Arriving> = parse(files)?;
        self.sync()?;
        let new = files.iter().filter(|file| !file.over);
        self.free_expressions(&id, new.map(|file| file.key.as_str()))?;
        let known = self.workspace.project().cast.get(&id);
        let known = known.map(|card| &card.expressions);
        if let Some(gone) = (files.iter())
            .find(|file| file.over && !known.is_some_and(|known| known.contains_key(&file.key)))
        {
            return Err(format!("`{id}` has no expression `{}` anymore", gone.key));
        }
        self.whole(|this| {
            for Arriving {
                key, from, layer, ..
            } in files
            {
                if let Some(layer) = layer {
                    let known = this.workspace.project().cast.get(&id);
                    if !known.is_some_and(|card| card.expressions.contains_key(&key)) {
                        this.stack_expression(id.clone(), key.clone())?;
                    }
                    let look = json!({ "expression": key, "outfit": outfit, "pose": pose });
                    this.give_layer(&id, layer, look, &from)?;
                    continue;
                }
                let (root, project) = (this.workspace.root(), this.workspace.project());
                let dress = Dress {
                    outfit: outfit.as_deref(),
                    pose: pose.as_deref(),
                };
                let picture =
                    import::expression(root, project, (&id, &key), dress, Path::new(&from));
                let picture = picture.map_err(chain)?;
                let path = vec!["expressions".to_owned(), key];
                this.set_character(id.clone(), path, json!(picture))?;
            }
            Ok(())
        })
    }

    /// The last thing that was done to several files at once, for whoever asks
    /// first: `{step, files}` to `turn_step` with, or `null`.
    pub fn last_step(&mut self) -> JsonValue {
        let last = self.last.take();
        json(&last.and_then(|step| {
            let files: Vec<_> = self.steps.get(&step)?.files().collect();
            Some(json!({ "step": step, "files": files }))
        }))
    }

    /// Takes a step back, or does it `again`: all of it, or nothing where one
    /// of its files was changed since.
    pub fn turn_step(&mut self, step: u32, again: bool) -> Result<(), String> {
        let turned = self.steps.get_mut(&step).ok_or("it is too long ago")?;
        if let Some(file) =
            (self.workspace.unsaved()).find(|file| turned.files().any(|of| of == *file))
        {
            return Err(format!("`{file}` has changes that are not saved"));
        }
        let turned = turned.turn(again);
        self.sync()?;
        turned
    }

    /// Makes the layers of a PSD file those of a character: of a new one named
    /// after the file without an `id`. What it did: `Drawn`.
    pub fn import_psd(&mut self, id: Option<String>, from: String) -> Result<JsonValue, String> {
        let named = import::key_of(Path::new(&from));
        if id.is_none() && self.workspace.project().cast.get(&named).is_some() {
            return Err(format!("there is a character `{named}` already"));
        }
        self.whole(|this| {
            let (root, project) = (this.workspace.root(), this.workspace.project());
            let drawn = layers::import_psd(root, project, id.as_deref(), Path::new(&from));
            Ok(json(&drawn.map_err(chain)?))
        })
    }

    /// Where the PSD file of a character is, when it is newer than the pictures
    /// that were made from it.
    pub fn newer_psd(&self, id: String) -> Option<String> {
        let (root, project) = (self.workspace.root(), self.workspace.project());
        let card = project.cast.get(&id)?;
        let file = root.join(&card.psd.as_ref()?.file);
        let changed = |file: &Path| std::fs::metadata(file)?.modified();
        let drawn = changed(&root.join(format!("characters/{id}.yaml"))).ok()?;
        let newer = changed(&file).ok()? > drawn;
        newer.then(|| file.to_string_lossy().into_owned())
    }

    /// Copies a model in, with all that belongs to it, and has the character
    /// played with it.
    pub fn import_model(&mut self, id: String, from: String) -> Result<(), String> {
        self.whole(|this| {
            let root = this.workspace.root();
            let (file, _) = models::copy(root, &id, Path::new(&from)).map_err(chain)?;
            let card = this.workspace.project().cast.get(&id);
            let has_one = card.is_some_and(|card| card.model.is_some());
            let (path, value) = match has_one {
                true => (vec!["model", "file"], json!(file)),
                false => (vec!["model"], json!({ "file": file })),
            };
            let path = path.into_iter().map(str::to_owned).collect();
            this.set_character(id, path, value)
        })
    }

    /// What is in the model of a character: `Described`, or `null` without one.
    pub fn model(&self, id: String) -> JsonValue {
        let card = self.workspace.project().cast.get(&id);
        json(&card.and_then(|card| self.workspace.models().described(card)))
    }

    /// Has an expression drawn with the layers of the card.
    pub fn stack_expression(&mut self, id: String, expression: String) -> Result<(), String> {
        let file = format!("characters/{id}.yaml");
        let path = ["expressions".to_owned(), expression];
        self.write(file, &path, Some(&JsonValue::Null), change::character)
    }

    /// Copies pictures in as layers over the others.
    pub fn add_layers(&mut self, id: String, from: Vec<String>) -> Result<(), String> {
        self.whole(|this| {
            let (root, project) = (this.workspace.root(), this.workspace.project());
            let from: Vec<_> = from.iter().map(Path::new).collect();
            let added = layers::add(root, project, &id, &from).map_err(chain)?;
            let mut layers = this.layers_of(&id)?;
            layers.extend(added);
            this.set_character(id, vec!["layers".to_owned()], json!(layers))
        })
    }

    /// Makes a file the picture of a layer as somebody looks now, the lowest
    /// layer being 0.
    pub fn replace_layer(
        &mut self,
        id: String,
        layer: usize,
        look: JsonValue,
        from: String,
    ) -> Result<(), String> {
        self.whole(|this| this.give_layer(&id, layer, look, &from))
    }

    /// Gives a layer a picture for each `expression`, `outfit` or `pose`, as
    /// many of those as `by` has, or one for all.
    pub fn vary_layer(
        &mut self,
        id: String,
        layer: usize,
        look: JsonValue,
        by: Vec<String>,
    ) -> Result<(), String> {
        let mut layers = self.layers_of(&id)?;
        let by: Vec<_> = by.iter().filter_map(|by| Naming::of(by)).collect();
        let look = Seen::of(look)?;
        self.whole(|this| {
            let place = layers.get_mut(layer).ok_or("there is no such layer")?;
            let (root, project) = (this.workspace.root(), this.workspace.project());
            *place = layers::vary(root, project, &id, place, &by, look.look()).map_err(chain)?;
            this.set_character(id, vec!["layers".to_owned()], json!(layers))
        })
    }

    /// Gives an `expression`, an `outfit` or a `pose` another name, in the card
    /// and in the names of its files.
    pub fn rename_look(
        &mut self,
        id: String,
        what: String,
        from: String,
        to: String,
    ) -> Result<(), String> {
        let what = Naming::of(&what).ok_or_else(|| format!("`{what}` has no names"))?;
        self.whole(|this| {
            let (root, project) = (this.workspace.root(), this.workspace.project());
            layers::rename(root, project, &id, what, &from, &to).map_err(chain)?;
            Ok(())
        })
    }

    fn give_layer(
        &self,
        id: &str,
        layer: usize,
        look: JsonValue,
        from: &str,
    ) -> Result<(), String> {
        let layers = self.layers_of(id)?;
        let layer = layers.get(layer).ok_or("there is no such layer")?;
        let look = Seen::of(look)?;
        let (root, project) = (self.workspace.root(), self.workspace.project());
        layers::replace(root, project, id, layer, look.look(), Path::new(from)).map_err(chain)
    }

    /// Whether a character can have these expressions as new ones.
    fn free_expressions<'a>(
        &self,
        id: &str,
        names: impl IntoIterator<Item = &'a str>,
    ) -> Result<(), String> {
        let card = self.workspace.project().cast.get(id);
        let card = card.ok_or_else(|| format!("the game has no character `{id}`"))?;
        let known = card.expressions.keys().map(|name| import::slug(name));
        let mut known: BTreeSet<String> = known.collect();
        for name in names {
            if name.is_empty() || import::slug(name) != name {
                return Err(format!("`{name}` is no name for an expression"));
            }
            if !known.insert(name.to_owned()) {
                return Err(format!("`{id}` has an expression `{name}` already"));
            }
        }
        Ok(())
    }

    fn layers_of(&self, id: &str) -> Result<Vec<Layer>, String> {
        let card = self.workspace.project().cast.get(id);
        let card = card.ok_or_else(|| format!("the game has no character `{id}`"))?;
        Ok(card.layers.clone())
    }

    /// What the model of a character does for an expression, in this outfit and
    /// this pose, as the stage hears it; `null` without a model.
    pub fn model_state(
        &self,
        id: String,
        expression: String,
        outfit: Option<String>,
        pose: Option<String>,
    ) -> JsonValue {
        let dress = Dress {
            outfit: outfit.as_deref(),
            pose: pose.as_deref(),
        };
        json(&self.workspace.project().model(&id, &expression, dress))
    }

    /// What an expression of a character is drawn with in this outfit and this
    /// pose: `{ layers, missing, description }`, or `null` without one.
    pub fn sprite(
        &self,
        id: String,
        expression: String,
        outfit: Option<String>,
        pose: Option<String>,
    ) -> JsonValue {
        let dress = Dress {
            outfit: outfit.as_deref(),
            pose: pose.as_deref(),
        };
        json(&snapshot::sprite(
            self.workspace.project(),
            &id,
            &expression,
            dress,
        ))
    }

    /// Makes a font file of the game known to Studio's text; the name of its
    /// family.
    pub async fn register_font(this: Instance<Self>, file: String) -> Result<String, String> {
        let path = this.with(|project| project.workspace.root().join(file));
        let data = blocking(move || std::fs::read(path));
        register_font(data.await.map_err(message)?.map_err(message)?).await
    }

    // Finding and writing

    /// The passages with every word of `query`.
    pub fn search(&mut self, query: String) -> Result<JsonValue, String> {
        let index = match &mut self.index {
            Some(index) => index,
            empty => {
                let file = self.workspace.cache().map(|folder| folder.join(INDEX));
                let index = file.map_err(message)?;
                empty.insert(Index::open(&index).map_err(message)?)
            }
        };
        if self.stale {
            index.update(self.workspace.project()).map_err(message)?;
            self.stale = false;
        }
        let found = find::find(&self.workspace, index, &query).map_err(message)?;
        Ok(json(&found))
    }

    /// What can be written at a place of `text`, the text of `file`.
    pub fn complete(&self, file: String, text: String, line: u32, column: u32) -> JsonValue {
        let at = Position {
            line: line as usize,
            column: column as usize,
        };
        let (project, report) = (self.workspace.project(), self.workspace.report());
        json(&complete::complete(project, report, &file, &text, at))
    }

    // Languages and voices

    /// The languages Kuroko knows: `{ tag, name }`, by what each calls itself.
    pub fn known_languages() -> JsonValue {
        let known = LANGUAGES.iter();
        known
            .map(|(tag, name)| json!({ "tag": tag, "name": name }))
            .collect()
    }

    /// The languages of the game, that of the scripts first, and how far each
    /// is in texts and in voices.
    pub fn languages(&self) -> JsonValue {
        let project = self.workspace.project();
        let locales = &project.manifest.locales;
        let made = project.translations().map(|made| &made.language);
        let damaged: Vec<_> = project.damaged_translations().collect();
        let supported = locales.supported.iter().map(String::as_str);
        let made = made.map(String::as_str).chain(damaged.iter().copied());
        let mut tags = vec![locales.default.as_str()];
        for tag in supported.chain(made) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        let languages = tags.into_iter().map(|tag| {
            let own = tag == locales.default;
            let progress = match own {
                true => Progress::default(),
                false => project.extract(tag).progress(),
            };
            let lines = project.voice_lines(Some(tag));
            let count = |which: fn(&&VoiceLine) -> bool| lines.iter().filter(which).count();
            json!({
                "tag": tag,
                "name": language_name(tag),
                "own": own,
                "offered": own || locales.supported.iter().any(|offered| offered == tag),
                "damaged": damaged.contains(&tag),
                "progress": progress,
                "wanted": count(|line| line.wanted),
                "recorded": count(|line| line.wanted && line.clip.is_some()),
            })
        });
        languages.collect()
    }

    /// How much there is to read: `Stats` of the project crate.
    pub fn stats(&self) -> JsonValue {
        json(&self.workspace.project().stats())
    }

    /// How many texts have no id yet: nothing can hold on to them.
    pub fn unnamed(&self) -> u32 {
        let texts = self.workspace.project().unfrozen_texts();
        texts.values().sum::<usize>() as u32
    }

    /// Gives every line an id, in every scene. The files that changed.
    pub fn name_lines(&mut self) -> Result<Vec<String>, String> {
        let mut files = Vec::new();
        for (file, frozen) in self.workspace.project().freeze_ids() {
            self.workspace.put(&file, &frozen.source).map_err(message)?;
            files.push(file);
        }
        self.stale = true;
        Ok(files)
    }

    /// Every text with its translation into `language`: `TextRow`s.
    pub fn texts(&self, language: String) -> JsonValue {
        json(&self.workspace.project().text_rows(&language))
    }

    /// Gives the text `key` a translation, or takes it out with an empty one.
    pub fn translate(&mut self, language: String, key: String, text: String) -> Result<(), String> {
        self.change_translation(&language, &key, |made| made.take(&key, text.trim()))
    }

    /// The translation of `key` is right as it is, although the game says
    /// something else now.
    pub fn confirm_text(&mut self, language: String, key: String) -> Result<(), String> {
        self.change_translation(&language, &key, |made| made.confirm(&key))
    }

    /// Writes the texts and their translation for others, as the name of `to`
    /// says: a table or a PO file.
    pub fn export_texts(&self, language: String, to: String) -> Result<(), String> {
        let to = Path::new(&to);
        let format = Format::of(to).map_err(chain)?;
        let text = exchange::write(self.workspace.project(), &language, format).map_err(chain)?;
        files::write(to, text).map_err(chain)
    }

    /// Takes in what came back from them; what it did: `Taken`.
    pub fn import_texts(&mut self, language: String, from: String) -> Result<JsonValue, String> {
        let taken = exchange::take(self.workspace.project(), &language, Path::new(&from));
        let (translation, taken) = taken.map_err(chain)?;
        self.whole(|this| this.keep_translation(&translation))?;
        Ok(json(&taken))
    }

    /// What everybody says in `language`, or in the language of the scripts:
    /// `Sheet`s of the tools.
    pub fn voices(&self, language: Option<String>) -> JsonValue {
        json(&voices::sheets(
            self.workspace.project(),
            language.as_deref(),
        ))
    }

    /// Writes what voice actors read into `folder`: how many files.
    pub fn write_voices(
        &self,
        language: Option<String>,
        folder: String,
        speaker: Option<String>,
        missing: bool,
    ) -> Result<u32, String> {
        let wanted = Wanted {
            speakers: speaker.into_iter().collect(),
            missing,
        };
        let project = self.workspace.project();
        let written = voices::write(project, language.as_deref(), &wanted, Path::new(&folder));
        let written = written.map_err(chain)?;
        Ok(written
            .iter()
            .map(|written| written.files.len())
            .sum::<usize>() as u32)
    }

    /// Takes in recordings and folders of them, or with `key` the one of that
    /// voice; what it did: `Takes`.
    pub fn import_voices(
        &mut self,
        language: Option<String>,
        from: Vec<String>,
        key: Option<String>,
    ) -> Result<JsonValue, String> {
        let from: Vec<PathBuf> = from.into_iter().map(PathBuf::from).collect();
        self.whole(|this| {
            let (root, project) = (this.workspace.root(), this.workspace.project());
            let language = language.as_deref();
            let takes = match key.as_ref().zip(from.first()) {
                Some((key, from)) => voices::take_one(root, project, language, key, from),
                None => voices::take(root, project, language, &from),
            };
            Ok(json(&takes.map_err(chain)?))
        })
    }

    // Rehearsing

    /// A session that plays the game as it is being edited.
    pub fn rehearse(&self) -> Result<KurokoSession, String> {
        self.game().map(|game| KurokoSession::of(Player::new(game)))
    }

    /// A session of a story of two lines and a menu in the look of the game,
    /// for arranging the screens on.
    pub fn rehearse_sample(
        &self,
        line: String,
        options: Vec<String>,
    ) -> Result<KurokoSession, String> {
        let game = self.sample(&line, &options)?;
        Ok(KurokoSession::of(Player::new(game)))
    }

    /// Gives such a session the look the game has now.
    pub fn refresh_sample(
        &self,
        session: &mut KurokoSession,
        line: String,
        options: Vec<String>,
    ) -> Result<JsonValue, String> {
        let step = session.player().reload(self.sample(&line, &options)?);
        step.map(|step| json(&step)).map_err(message)
    }

    /// Gives `session` the latest edits; the step it is at, or `null`.
    pub fn refresh(&self, session: &mut KurokoSession) -> Result<JsonValue, String> {
        let step = session.player().reload(self.game()?);
        step.map(|step| json(&step)).map_err(message)
    }

    /// The beat a caret at a place of `file` is at, or `null`.
    pub fn beat_at(&self, file: String, line: u32, column: u32) -> JsonValue {
        let at = Position {
            line: line as usize,
            column: column as usize,
        };
        let scene = self.workspace.project().scene_in(&file);
        json(&scene.and_then(|scene| scene.anchor_at(at.offset(&scene.source))))
    }

    /// Where a beat is written: `{ file, range }`, or `null`.
    pub fn place_of(&self, anchor: JsonValue) -> Result<JsonValue, String> {
        let anchor: BeatAnchor = parse(anchor)?;
        let project = self.workspace.project();
        let place = project.find_beat(&anchor).and_then(|found| {
            let scene = project.scene(&found.scene)?;
            let beats = scene.label_beats(&found.label)?;
            let beat = beats.beats.get(found.ordinal?)?;
            let range = Lines::new(&scene.source).range(beat.span.start, beat.span.end);
            Some(json!({ "file": scene.file, "range": range }))
        });
        Ok(place.unwrap_or(JsonValue::Null))
    }

    /// Holds the beat `anchor`, for writing at it once the script may be another
    /// one: `HeldBeat` of the project crate, or `null` when it is not there.
    pub fn hold_beat(&self, anchor: JsonValue) -> Result<JsonValue, String> {
        Ok(json(&self.workspace.project().hold_beat(&parse(anchor)?)))
    }

    /// What became of a beat that was held: `TracedBeat`. Unlike `place_of` it
    /// settles for no other one.
    pub fn trace_beat(&self, held: JsonValue) -> Result<JsonValue, String> {
        Ok(json(&self.workspace.project().trace_beat(&parse(held)?)))
    }

    /// Lets `session` be heard, or not.
    pub fn sound(&self, session: &mut KurokoSession, on: bool) {
        match on {
            true => session.player().play_sound(),
            false => session.player().mute(),
        }
    }

    // What is changed on the stage: each is the scene with the change at the
    // beat `anchor`, as `{ file, text }`

    /// `character` stands at `(x, y)`.
    pub fn place(
        &self,
        anchor: JsonValue,
        character: String,
        x: f64,
        y: f64,
    ) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::place(project, &parse(anchor)?, &character, (x, y)).map(changed)
    }

    /// `character`, who is not on the stage, comes in: at `(x, y)`, or where
    /// there is room.
    pub fn enter(
        &self,
        anchor: JsonValue,
        character: String,
        expression: Option<String>,
        x: Option<f64>,
        y: Option<f64>,
    ) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        let expression = expression.as_deref();
        stage::enter(project, &parse(anchor)?, &character, expression, x.zip(y)).map(changed)
    }

    /// `character` shows `expression`.
    pub fn express(
        &self,
        anchor: JsonValue,
        character: String,
        expression: String,
    ) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::express(project, &parse(anchor)?, &character, &expression).map(changed)
    }

    /// `character` wears or stands in `value`: `what` is `outfit` or `pose`.
    pub fn dress(
        &self,
        anchor: JsonValue,
        character: String,
        what: String,
        value: String,
    ) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::dress(project, &parse(anchor)?, &character, &what, &value).map(changed)
    }

    /// The prop `key` stands at `(x, y)`; it comes in if it is not there.
    pub fn place_prop(
        &self,
        anchor: JsonValue,
        key: String,
        x: f64,
        y: f64,
    ) -> Result<JsonValue, String> {
        let at = Some((x, y));
        self.change_prop(anchor, &key, |values| values.at = at)
    }

    /// The prop `key` is `size` of the stage high.
    pub fn size_prop(
        &self,
        anchor: JsonValue,
        key: String,
        size: f64,
    ) -> Result<JsonValue, String> {
        self.change_prop(anchor, &key, |values| values.size = Some(size))
    }

    /// The prop `key` goes.
    pub fn clear_prop(&self, anchor: JsonValue, key: String) -> Result<JsonValue, String> {
        self.change_prop(anchor, &key, |values| values.clear = true)
    }

    /// The picture `key` is behind everything: `kind` is `bg` or `cg`.
    pub fn backdrop(
        &self,
        anchor: JsonValue,
        kind: String,
        key: String,
    ) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::backdrop(project, &parse(anchor)?, &kind, &key).map(changed)
    }

    /// The file `key` plays: `kind` is `bgm`, `bgs`, `se`, `voice` or `video`.
    pub fn play(&self, anchor: JsonValue, kind: String, key: String) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::play(project, &parse(anchor)?, &kind, &key).map(changed)
    }

    /// The picture that comes follows the mask `mask`: where none comes, `key`
    /// of `kind`, which is there, comes again.
    pub fn reveal(
        &self,
        anchor: JsonValue,
        mask: String,
        kind: String,
        key: String,
    ) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::reveal(project, &parse(anchor)?, &mask, (&kind, &key)).map(changed)
    }

    /// Other words are said.
    pub fn say(&self, anchor: JsonValue, words: String) -> Result<JsonValue, String> {
        let project = self.workspace.project();
        stage::say(project, &parse(anchor)?, &words).map(changed)
    }

    /// The words of the beat `anchor`, with their tags; `null` without any.
    pub fn words(&self, anchor: JsonValue) -> Result<Option<String>, String> {
        Ok(stage::words(self.workspace.project(), &parse(anchor)?))
    }

    /// The key that the words of the beat `anchor` have among `texts`; `null`
    /// without words, or without an id for them.
    pub fn text_key(&self, anchor: JsonValue) -> Result<Option<String>, String> {
        Ok(stage::text_key(self.workspace.project(), &parse(anchor)?))
    }

    // The whole game

    /// Starts the saved game in a program of its own; what keeps it from
    /// starting otherwise. `said` hears where the story is, and its end.
    pub async fn playtest(
        this: Instance<Self>,
        #[args(what)] progress: Callback<String>,
        #[args(event)] said: Callback<JsonValue>,
    ) -> Result<StudioPlaytest, String> {
        let root = this.with(|project| project.workspace.root().to_owned());
        let folder = root.clone();
        let prepared = with_progress(progress, move |progress| {
            kuroko_tools::playtest::prepare(progress, &folder)
        });
        let program = match prepared.await? {
            kuroko_tools::playtest::Prepared::Ready(program) => program,
            kuroko_tools::playtest::Prepared::Errors(errors) => {
                return Ok(StudioPlaytest {
                    running: None,
                    errors: json(&errors),
                });
            }
        };
        let (say, mut heard) = mpsc::unbounded_channel::<Said>();
        let playtest = Playtest::start(&program, &root, move |what| {
            let _ = say.send(what);
        });
        spawn(async move {
            while let Some(what) = heard.recv().await {
                said.post(json(&what));
            }
        });
        Ok(StudioPlaytest {
            running: Some(playtest.map_err(message)?),
            errors: JsonValue::Null,
        })
    }

    /// Gives a playtest the latest edits, saved or not. Whether it listens.
    pub fn send_edits(&self, playtest: &mut StudioPlaytest) -> Result<bool, String> {
        let bundle = ProjectBundle::new(&self.workspace.source()).map_err(message)?;
        Ok(playtest.ask(&RemoteCommand::Reload { bundle }))
    }

    /// Exports the saved game to `folder` for `target`, which another export
    /// may be in; the exporter's report.
    pub async fn export(
        this: Instance<Self>,
        target: String,
        folder: String,
        #[args(what)] progress: Callback<String>,
    ) -> Result<JsonValue, String> {
        let root = this.with(|project| project.workspace.root().to_owned());
        let target = Target::ALL
            .into_iter()
            .find(|known| known.name() == target)
            .ok_or_else(|| format!("there is no target `{target}`"))?;
        let out = PathBuf::from(folder);
        let report = with_progress(progress, move |progress| {
            kuroko_tools::export::run(progress, &root, target, &out)
        });
        Ok(json(&report.await?))
    }
}

/// For Rust.
impl StudioProject {
    fn stamp_of(&self, kind: AssetKind, key: &str) -> Option<String> {
        let file = self.workspace.project().asset(kind, key)?;
        let (written, length) = pictures::stamp(&self.workspace.root().join(file))?;
        let written = written.duration_since(UNIX_EPOCH).unwrap_or_default();
        Some(format!("{}-{length}", written.as_nanos()))
    }

    /// Does something to several files of the game: all of it, or nothing where
    /// it fails. `last_step` has it afterwards.
    fn whole<T>(
        &mut self,
        change: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String> {
        let before = Before::look(self.workspace.root()).map_err(message)?;
        self.stale = true;
        let done = change(self);
        let step = before.done().map_err(message)?;
        let done = match (done, step) {
            (Err(error), Some(mut step)) => match step.turn(false) {
                Ok(()) => Err(error),
                Err(left) => Err(format!("{error}, and not all of it is as it was: {left}")),
            },
            (done, None) => done,
            (done, Some(step)) => {
                self.remember(step);
                done
            }
        };
        self.sync()?;
        done
    }

    /// Has a step for `last_step` and `turn_step`.
    fn remember(&mut self, step: Step) {
        let number = self.steps.last_key_value().map_or(1, |(last, _)| last + 1);
        self.steps.insert(number, step);
        self.steps.retain(|step, _| step + KEPT > number);
        self.last = Some(number);
    }

    /// Where pictures for agents are put, one in place of the other.
    fn picture(&self) -> Result<PathBuf, String> {
        Ok(self.workspace.cache().map_err(message)?.join(PICTURE))
    }

    fn change_prop(
        &self,
        anchor: JsonValue,
        key: &str,
        change: impl FnOnce(&mut stage::PropValues),
    ) -> Result<JsonValue, String> {
        let mut values = stage::PropValues::default();
        change(&mut values);
        let project = self.workspace.project();
        stage::prop(project, &parse(anchor)?, key, values).map(changed)
    }

    fn change_translation(
        &mut self,
        language: &str,
        key: &str,
        change: impl FnOnce(&mut Translation) -> bool,
    ) -> Result<(), String> {
        exchange::readable(self.workspace.project(), language).map_err(chain)?;
        let mut translation = self.workspace.project().extract(language);
        if !change(&mut translation) {
            return Err(format!("the game has no text `{key}` anymore"));
        }
        self.keep_translation(&translation)
    }

    fn keep_translation(&mut self, translation: &Translation) -> Result<(), String> {
        let file = translation_file(&translation.language);
        let text = exchange::file_of(translation);
        let kept = match self.workspace.text(&file).is_some() {
            true => self.workspace.put(&file, &text),
            false => self.workspace.create(&file, &text),
        };
        kept.map_err(message)
    }

    fn game(&self) -> Result<Game, String> {
        let game = Game::from_source(&self.workspace.source()).map_err(message)?;
        Ok(game.in_folder(self.workspace.root()))
    }

    fn sample(&self, line: &str, options: &[String]) -> Result<Game, String> {
        let project = self.workspace.project();
        let source = Sample::of(self.workspace.source(), project, line, options)?;
        let game = Game::from_source(&source).map_err(message)?;
        Ok(game.in_folder(self.workspace.root()))
    }

    /// A name after `title` that no file has yet.
    fn free_name(&self, title: &str, fallback: &str, file: impl Fn(&str) -> String) -> String {
        let slug = import::slug(title);
        let name = if slug.is_empty() { fallback } else { &slug };
        let numbered = (2..).map(|n| format!("{name}_{n}"));
        std::iter::once(name.to_owned())
            .chain(numbered)
            .find(|name| !self.workspace.has(&file(name)))
            .unwrap_or_default()
    }

    fn add(&mut self, file: String, text: &str) -> Result<String, String> {
        self.stale = true;
        self.workspace.create(&file, text).map_err(message)?;
        Ok(file)
    }

    fn set(
        &mut self,
        file: String,
        path: &[String],
        value: &JsonValue,
        change: Change,
    ) -> Result<(), String> {
        self.write(file, path, (!value.is_null()).then_some(value), change)
    }

    fn write(
        &mut self,
        file: String,
        path: &[String],
        value: Option<&JsonValue>,
        change: Change,
    ) -> Result<(), String> {
        let text = self.workspace.text(&file);
        let text = text.ok_or_else(|| format!("the game has no file `{file}`"))?;
        let path: Vec<_> = path.iter().map(String::as_str).collect();
        let text = change(text, &path, value)?;
        self.stale = true;
        self.workspace.put(&file, &text).map_err(message)
    }
}

/// How many steps can be taken back.
const KEPT: u32 = 100;

/// Somebody who is new to the game.
#[derive(Deserialize)]
struct Newcomer {
    name: String,
    color: String,
}

/// A file on its way into the game.
#[derive(Deserialize)]
struct Arriving {
    key: String,
    from: String,
    /// Whether it is to take the place of what is there.
    #[serde(default)]
    over: bool,
    /// The version of what is there that was looked at for that.
    was: Option<String>,
    /// The layer of the character it is the picture of.
    layer: Option<usize>,
}

fn asset_kind(name: &str) -> Result<AssetKind, String> {
    AssetKind::named(name).ok_or_else(|| format!("no asset is a `{name}`"))
}

/// How somebody is looked at: an expression, and an outfit and a pose where they
/// have any.
#[derive(Deserialize)]
struct Seen {
    expression: String,
    outfit: Option<String>,
    pose: Option<String>,
}

impl Seen {
    fn of(value: JsonValue) -> Result<Self, String> {
        parse(value)
    }

    fn look(&self) -> Look<'_> {
        Look {
            expression: &self.expression,
            dress: Dress {
                outfit: self.outfit.as_deref(),
                pose: self.pose.as_deref(),
            },
        }
    }
}

/// Changes the value at a path of a file's text.
type Change = fn(&str, &[&str], Option<&JsonValue>) -> Result<String, String>;

/// A game that runs in a program of its own.
#[class]
pub struct StudioPlaytest {
    running: Option<Playtest>,
    errors: JsonValue,
}

#[class]
impl StudioPlaytest {
    /// What kept the game from starting, or `null`.
    #[getter]
    pub fn errors(&self) -> JsonValue {
        self.errors.clone()
    }

    /// Asks the game for something. Whether it listens.
    pub fn send(&mut self, command: JsonValue) -> Result<bool, String> {
        let command = parse(command)?;
        Ok(self.ask(&command))
    }

    /// Asks the game to close; it is made to when it does not.
    pub fn stop(&mut self) {
        if let Some(running) = &mut self.running {
            running.stop();
        }
    }
}

/// For Rust.
impl StudioPlaytest {
    fn ask(&mut self, command: &RemoteCommand) -> bool {
        let running = self.running.as_mut();
        running.is_some_and(|running| running.send(command))
    }
}

/// Scenes as documents of the visual editor. `own` are the directives of the
/// game that is open, as its snapshot has them.
#[module]
pub struct StudioScript;

#[module]
impl StudioScript {
    /// The document of a scene, where each of its blocks is written, and how
    /// deep each is inside conditions.
    pub fn read(source: String, own: JsonValue) -> Result<JsonValue, String> {
        let Placed { doc, spans } = Doc::read(&source, &shorthands(own)?);
        Ok(placed(&doc, &source, &spans))
    }

    /// `source` with the edited document in it. What was not edited stays as
    /// it is written.
    pub fn merge(source: String, doc: JsonValue, own: JsonValue) -> Result<JsonValue, String> {
        let doc = Doc::from_json(&doc).map_err(message)?;
        let merged = doc.merge(&source, &shorthands(own)?);
        let mut placed = placed(&doc, &merged.text, &merged.spans);
        placed["text"] = json!(merged.text);
        Ok(placed)
    }

    /// The form of a directive.
    pub fn card(source: String, own: JsonValue) -> Result<JsonValue, String> {
        card::read(&source, &shorthands(own)?).map(|card| json(&card))
    }

    /// `source` with one field of its form changed, or left out.
    pub fn set_field(
        source: String,
        key: String,
        value: Option<String>,
        own: JsonValue,
    ) -> Result<String, String> {
        card::with(&source, &key, value.as_deref(), &shorthands(own)?)
    }

    /// `value` as an expression writes it.
    pub fn literal(value: JsonValue) -> Result<String, String> {
        parse(value).map(card::literal)
    }

    /// The directives that a choice's option or a `{do: ...}` runs, one by one.
    pub fn actions(source: String, own: JsonValue) -> Result<Vec<String>, String> {
        Ok(card::split_actions(&source, &shorthands(own)?))
    }

    /// What is wrong with an expression, or `null`.
    pub fn expression_problem(source: String) -> Option<String> {
        card::check_expr(&source)
    }

    /// A condition as its comparisons, `{ any, tests: [{ variable, op,
    /// value }] }`; `null` for one that is more than that.
    pub fn condition(source: String) -> JsonValue {
        json(&condition::read(&source))
    }

    /// The comparisons of `condition`, as the script writes them.
    pub fn write_condition(condition: JsonValue) -> Result<String, String> {
        parse::<Condition>(condition)?.write()
    }

    /// The visual editor's nodes and marks:
    /// `{ nodes: [[name, spec]], marks: [[name, spec]] }`.
    pub fn schema() -> JsonValue {
        editor::schema()
    }

    /// Every directive: `{ name, example, about, row }`. `row`: it stands in
    /// a row with its neighbors.
    pub fn directives() -> JsonValue {
        let known = complete::DIRECTIVES.iter();
        known
            .map(|(name, example, about)| {
                let row = card::in_row(name);
                json!({ "name": name, "example": example, "about": about, "row": row })
            })
            .collect()
    }
}

fn shorthands(own: JsonValue) -> Result<Shorthands, String> {
    parse(own).map(snapshot::shorthands)
}

fn placed(doc: &Doc, source: &str, spans: &[Option<(usize, usize)>]) -> JsonValue {
    let lines = Lines::new(source);
    let ranges: Vec<_> = spans
        .iter()
        .map(|span| span.map(|(start, end)| lines.range(start, end)))
        .collect();
    json!({ "doc": doc.to_json(), "ranges": ranges, "depths": doc.depths() })
}

/// Runs `work` on another thread and hands on what it says it is doing.
async fn with_progress<T: Send + 'static>(
    progress: Callback<String>,
    work: impl FnOnce(&dyn Fn(&str)) -> anyhow::Result<T> + Send + 'static,
) -> Result<T, String> {
    let (say, mut said) = mpsc::unbounded_channel::<String>();
    let done = blocking(move || {
        let progress = move |what: &str| {
            let _ = say.send(what.to_owned());
        };
        work(&progress)
    });
    while let Some(what) = said.recv().await {
        progress.post(what);
    }
    done.await.map_err(message)?.map_err(chain)
}

/// What `resolve` and `restore` say when there is another version by now.
fn moved() -> JsonValue {
    json!({ "moved": true, "kept": null })
}

fn changed((file, text): stage::Changed) -> JsonValue {
    json!({ "file": file, "text": text })
}

fn json(value: &impl Serialize) -> JsonValue {
    // These types have string keys and no failing serializers.
    serde_json::to_value(value).expect("it is JSON")
}

/// The picture agents asked for last, in the game's cache.
const PICTURE: &str = "stage.png";

fn captured((width, height): (u32, u32)) -> Result<JsonValue, String> {
    let file = format!("{}/{PICTURE}", cache::CACHE);
    Ok(json!({ "file": file, "width": width, "height": height }))
}

fn parse<T: DeserializeOwned>(value: JsonValue) -> Result<T, String> {
    serde_json::from_value(value).map_err(message)
}

fn message(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// An error with what caused it.
fn chain(error: anyhow::Error) -> String {
    format!("{error:#}")
}
