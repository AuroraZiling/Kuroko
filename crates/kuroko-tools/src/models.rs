//! The models that characters are played with: what is in them, and taking them
//! into a game.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use anyhow::{Context as _, anyhow, bail};
use kuroko_model::{About, Readers, beside};
use kuroko_project::{AssetKind, Character, ModelKind, ModelLook, ModelSource, Project};
use kuroko_script::{Code, Diagnostic};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{Game, cache, change, files, layers};

/// What is in the models of a game. A file is read again once it changed.
pub struct Models {
    root: PathBuf,
    readers: Readers,
    read: BTreeMap<String, (Stamp, Result<Arc<About>, String>)>,
}

/// When a file was written, and how long it is.
type Stamp = Option<(SystemTime, u64)>;

impl Models {
    /// Those of the game at `root` that need nothing else to be read, which are
    /// the ones of Inochi2D.
    pub fn new(root: &Path) -> Self {
        Self::with_readers(root, Readers::default())
    }

    /// Those of the game at `root` that `readers` can read.
    pub fn with_readers(root: &Path, readers: Readers) -> Self {
        Self {
            root: root.to_owned(),
            readers,
            read: BTreeMap::new(),
        }
    }

    /// What the model in the game's file `file` has, or why it cannot be shown.
    /// `None` where this program has no reader for it.
    pub fn about(&mut self, file: &str) -> Option<Result<Arc<About>, String>> {
        if !self.readers.takes(file) {
            return None;
        }
        let stamp = fs::metadata(self.root.join(file)).ok();
        let stamp = stamp.and_then(|now| Some((now.modified().ok()?, now.len())));
        if let Some((_, about)) = self.read.get(file).filter(|(then, _)| *then == stamp) {
            return Some(about.clone());
        }
        let model = self.readers.read(file, |file| {
            fs::read(self.root.join(file)).map_err(|error| error.to_string())
        });
        let about = match model {
            Ok(model) => Ok(Arc::new(model.about().clone())),
            Err(error) => Err(error.to_string()),
        };
        self.read.insert(file.to_owned(), (stamp, about.clone()));
        Some(about)
    }

    /// What the cards say of their models that is not so. Nobody has to wait
    /// for a model to be done, so these are no errors.
    pub(crate) fn problems(&mut self, project: &Project) -> Vec<Diagnostic> {
        let mut problems = Vec::new();
        for card in project.cast.iter() {
            let Some(model) = &card.model else { continue };
            if project.model_files(&model.file).is_empty() {
                continue;
            }
            let found = match self.about(&model.file) {
                None => continue,
                Some(Ok(about)) => wrong_names(card, model, &about),
                Some(Err(reason)) => {
                    let message = format!(
                        "the model `{}` cannot be shown, so the pictures of the card are: {reason}",
                        model.file
                    );
                    vec![(model.file.clone(), message, None)]
                }
            };
            for (at, message, help) in found {
                let problem = project.about_card(&card.id, &at, Code::Model, message);
                problems.extend(problem.map(|problem| match help {
                    Some(help) => problem.with_help(help),
                    None => problem,
                }));
            }
        }
        problems
    }
}

/// What to look for in a card, what is wrong there, and how to make it right.
type Wrong = (String, String, Option<String>);

/// What `card` says of its model that the model does not have, and the looks
/// that do nothing.
fn wrong_names(card: &Character, model: &ModelSource, about: &About) -> Vec<Wrong> {
    let mut wrong = Vec::new();
    let (id, motions) = (&card.id, names_of(about));
    let mut miss = |what: &str, name: &str, known: Vec<&str>| {
        if known.contains(&name) {
            return;
        }
        let help = match &known[..] {
            [] => format!("it has no {what}s"),
            known => format!("it has {}", known.join(", ")),
        };
        let message = format!("the model of `{id}` has no {what} `{name}`");
        wrong.push((name.to_owned(), message, Some(help)));
    };
    let parameters = || about.parameters.iter().map(|one| one.name.as_str());
    let looks = || model.looks().map(|(.., look)| look);
    let told = looks().filter_map(|look| look.motion.as_deref());
    for name in unique(model.idle.as_deref().into_iter().chain(told)) {
        miss("motion", name, motions.clone());
    }
    let slides = model.mouth.iter().chain(&model.blink);
    let slides = slides.map(|slide| slide.parameter.as_str());
    let held = looks().flat_map(|look| look.parameters.keys().map(String::as_str));
    for name in unique(slides.chain(held)) {
        miss("parameter", name, parameters().collect());
    }
    for name in unique(looks().filter_map(|look| look.skin.as_deref())) {
        miss(
            "skin",
            name,
            about.skins.iter().map(String::as_str).collect(),
        );
    }

    let does = |looks: &BTreeMap<String, ModelLook>, name: &str| looks.contains_key(name);
    let faces = card.expressions.keys().map(String::as_str);
    let faces = faces.filter(|face| card.default_expression() != Some(face));
    let faces = faces.filter(|face| !does(&model.expressions, face) && !motions.contains(face));
    // The first of these is how it is at rest.
    let poses = card.poses.iter().skip(1).map(String::as_str);
    let poses = poses.filter(|pose| !does(&model.poses, pose));
    let outfits = card.outfits.iter().skip(1).map(String::as_str);
    let outfits = outfits.filter(|outfit| !does(&model.outfits, outfit));
    let idle = [("expression", faces.collect::<Vec<_>>())];
    let idle = idle
        .into_iter()
        .chain([("pose", poses.collect()), ("outfit", outfits.collect())]);
    for (what, names) in idle {
        for name in names {
            let message = format!("the model of `{id}` does nothing for the {what} `{name}`");
            let help = match what {
                "expression" => format!(
                    "say in `model.expressions` what it does, or give a motion of it the name \
                     `{name}`"
                ),
                _ => format!("say in `model.{what}s` what it does"),
            };
            wrong.push((name.to_owned(), message, Some(help)));
        }
    }
    wrong
}

/// What a model can be told to do: its motions, and the expressions it comes
/// with.
pub fn names_of(about: &About) -> Vec<&str> {
    let motions = about.motions.iter().map(|motion| motion.name.as_str());
    let faces = about.expressions.iter().map(String::as_str);
    motions.chain(faces).collect()
}

fn unique<'a>(names: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
    names.collect()
}

/// Makes the model in the file `from` the one that the character `id` of the
/// game at `root` is played with, and returns the files of the game that
/// changed.
pub fn take_in(
    root: &Path,
    project: &Project,
    id: &str,
    from: &Path,
) -> anyhow::Result<Vec<String>> {
    let Some(card) = project.cast.get(id) else {
        bail!("the game has no character `{id}`: the key of a model is whose it is");
    };
    let (file, mut changed) = copy(root, id, from)?;
    if card.model.as_ref().map(|model| &model.file) != Some(&file) {
        let place = format!("characters/{id}.yaml");
        let path = files::inside(root, &place).context("the card is not a file of the game")?;
        layers::edit(&path, &place, |text| with_model(&text, card, &file))?;
        changed.push(place);
    }
    Ok(changed)
}

/// The card in `text` with the model in `file`, and what it said of another
/// one before.
fn with_model(text: &str, card: &Character, file: &str) -> Result<String, String> {
    let (path, value): (&[&str], Value) = match &card.model {
        Some(_) => (&["model", "file"], json!(file)),
        None => (&["model"], json!({ "file": file })),
    };
    change::character(text, path, Some(&value))
}

/// Copies the model in the file `from`, with all that belongs to it, to where
/// that of the character `id` is in the game at `root`. Returns its file there,
/// and every one that was written. What was there before goes to
/// `.cache/recovered`. A model that is in the game already stays where it is.
pub fn copy(root: &Path, id: &str, from: &Path) -> anyhow::Result<(String, Vec<String>)> {
    let trouble = || format!("cannot take over “{}”", from.display());
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    let kind = ModelKind::of(&name).ok_or_else(|| {
        anyhow!(
            "“{name}” is no model: those of Inochi2D end with .inp or .inx, those of Live2D with \
             .model3.json and those of Spine with .skel or .json"
        )
    })?;
    let folder = AssetKind::Model.directories()[0];
    let real = fs::canonicalize(from).with_context(trouble)?;
    let models = fs::canonicalize(root.join(folder)).ok();
    if let Some(inside) =
        models.and_then(|models| real.strip_prefix(models).ok().map(Path::to_owned))
    {
        let inside = inside.to_string_lossy().replace('\\', "/");
        return Ok((format!("{folder}{inside}"), Vec::new()));
    }

    let (folder, names) = match kind {
        ModelKind::Inochi2d => {
            let format = name.rsplit_once('.').map_or("", |(_, format)| format);
            let own = format!("{id}.{}", format.to_lowercase());
            (folder.to_owned(), vec![(name.to_string(), own)])
        }
        ModelKind::Live2d | ModelKind::Spine => {
            let content = fs::read(from).with_context(trouble)?;
            let mut names = vec![name.to_string()];
            names.extend(match kind {
                ModelKind::Live2d => of_live2d(&content).with_context(trouble)?,
                _ => of_spine(from, &content).with_context(trouble)?,
            });
            let names = names.into_iter().map(|name| (name.clone(), name));
            (format!("{folder}{id}/"), names.collect())
        }
    };
    let beside_it = from.parent().unwrap_or(Path::new(""));
    // All of it is there before anything in the game changes.
    let mut contents = Vec::new();
    for (name, own) in &names {
        let own = beside(&format!("{folder}_"), own)?;
        let content = fs::read(beside_it.join(name));
        let missing = || format!("“{name}”, which belongs to the model, cannot be read");
        contents.push((own, content.with_context(missing)?));
    }
    let file = contents[0].0.clone();
    let mut written = Vec::new();
    for (own, content) in contents {
        let to = files::inside(root, &own);
        let to = to.ok_or_else(|| anyhow!("`{own}` is not a file of the game"))?;
        if fs::read(&to).is_ok_and(|there| there == content) {
            continue;
        }
        if let Some(folder) = to.parent() {
            fs::create_dir_all(folder).with_context(trouble)?;
        }
        if to.is_file() {
            fs::rename(&to, cache::recovered(root, &own)?).with_context(trouble)?;
        }
        fs::write(&to, content).with_context(trouble)?;
        written.push(own);
    }
    Ok((file, written))
}

/// The files that a `.model3.json` names.
fn of_live2d(content: &[u8]) -> anyhow::Result<Vec<String>> {
    fn strings(value: &Value, key: &str, names: &mut BTreeSet<String>) {
        match value {
            Value::String(name) if key != "Name" && !name.is_empty() => {
                names.insert(name.clone());
            }
            Value::Array(all) => all.iter().for_each(|one| strings(one, key, names)),
            Value::Object(all) => all.iter().for_each(|(key, one)| strings(one, key, names)),
            _ => {}
        }
    }
    let model: Value = serde_json::from_slice(content)?;
    let mut names = BTreeSet::new();
    let Some(files) = model.get("FileReferences") else {
        bail!("it names no files");
    };
    // Sounds of motions are not played: the story has voices of its own.
    if let Some(files) = files.as_object() {
        for (key, value) in files {
            match (key.as_str(), value.as_object()) {
                ("Motions", Some(groups)) => {
                    let motions = groups.values().filter_map(Value::as_array).flatten();
                    let motions = motions.filter_map(|motion| motion.get("File")?.as_str());
                    names.extend(motions.map(str::to_owned));
                }
                _ => strings(value, key, &mut names),
            }
        }
    }
    Ok(names.into_iter().collect())
}

/// The atlas of a Spine model, and the pictures that it names.
fn of_spine(from: &Path, content: &[u8]) -> anyhow::Result<Vec<String>> {
    let is_json = content.trim_ascii_start().first() == Some(&b'{');
    let is_skeleton = |text: &Value| text.get("skeleton").is_some() || text.get("bones").is_some();
    if is_json && !serde_json::from_slice(content).is_ok_and(|text| is_skeleton(&text)) {
        bail!("it is no model of Spine");
    }
    let atlas = from.with_extension("atlas");
    let name = atlas.file_name().unwrap_or_default().to_string_lossy();
    let text = fs::read_to_string(&atlas);
    let text = text.with_context(|| format!("its atlas “{name}” has to be beside it"))?;
    let pictures = text.lines().map(str::trim_end).filter(|line| {
        let format = line
            .rsplit_once('.')
            .map(|(_, format)| format.to_lowercase());
        let is_picture = |format: String| ["png", "jpg", "jpeg", "webp"].contains(&&format[..]);
        !line.contains(':') && format.is_some_and(is_picture)
    });
    let mut names = vec![name.to_string()];
    names.extend(pictures.map(str::to_owned));
    names.dedup();
    Ok(names)
}

/// The model of a character, as those hear of it who write the card.
#[derive(Debug, Clone, Serialize)]
pub struct Described {
    /// Whose it is.
    pub character: String,
    /// Its file in the game.
    pub file: String,
    /// What it was made with.
    pub kind: Option<&'static str>,
    /// Whether every player shows it. Others show the pictures of the card
    /// unless they were built with what plays such models.
    pub everywhere: bool,
    /// What it has; nothing where this program cannot read it.
    pub has: Option<About>,
    /// Why it cannot be shown.
    pub problem: Option<String>,
}

impl Models {
    /// The model of `card`, as it was when the game was last checked.
    pub fn described(&self, card: &Character) -> Option<Described> {
        let file = &card.model.as_ref()?.file;
        let kind = ModelKind::of(file);
        let (has, problem) = match self.read.get(file) {
            Some((_, Ok(about))) => (Some(About::clone(about)), None),
            Some((_, Err(reason))) => (None, Some(reason.clone())),
            None => (None, None),
        };
        Some(Described {
            character: card.id.clone(),
            file: file.clone(),
            kind: kind.map(ModelKind::name),
            everywhere: kind.is_some_and(ModelKind::is_everywhere),
            has,
            problem,
        })
    }
}

/// The model of the character `id`, after the one in `from` became it.
pub fn describe(dir: &Path, id: &str, from: Option<&Path>) -> anyhow::Result<Described> {
    let mut game = Game::open(dir)?;
    if let Some(from) = from {
        take_in(dir, game.project(), id, from)?;
        game = Game::open(dir).context("the model is in the game now")?;
    }
    let card = game.project().cast.get(id);
    let card = card.ok_or_else(|| anyhow!("the game has no character `{id}`"))?;
    let described = game.models.described(card);
    described.ok_or_else(|| anyhow!("`{id}` has no model"))
}

#[cfg(test)]
mod tests {
    use kuroko_model::sample;
    use kuroko_project::DirSource;

    use super::*;

    const MANIFEST: &str =
        r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#;

    fn write(root: &Path, file: &str, content: impl AsRef<[u8]>) {
        files::write(&root.join(file), content).expect("written");
    }

    /// A game with Rin, whose card says `more`, and a folder with models.
    fn game(more: &str) -> tempfile::TempDir {
        let game = tempfile::tempdir().expect("a folder");
        write(game.path(), "game/kuroko.json", MANIFEST);
        write(
            game.path(),
            "game/scenes/a.scene.md",
            "## start\n@ending done\n",
        );
        let card =
            format!("id: rin\nname: Rin # she\n{more}expressions:\n  normal: rin.png\n  smile:\n");
        write(game.path(), "game/characters/rin.yaml", card);
        write(game.path(), "Doll.INP", sample::doll());
        game
    }

    #[test]
    fn a_model_is_taken_in_with_what_belongs_to_it() {
        let folder = game("");
        let root = folder.path().join("game");
        let take = |from: &str| {
            let project = Project::load(&DirSource::new(&root).unwrap())
                .unwrap()
                .project;
            take_in(&root, &project, "rin", &folder.path().join(from))
        };
        let card = || fs::read_to_string(root.join("characters/rin.yaml")).unwrap();
        assert_eq!(
            take("Doll.INP").unwrap(),
            ["assets/models/rin.inp", "characters/rin.yaml"]
        );
        assert!(
            card().contains("name: Rin # she\n") && card().contains("rin.inp"),
            "{}",
            card()
        );
        // Nothing changed since.
        assert_eq!(take("Doll.INP").unwrap(), [""; 0]);
        assert_eq!(take("game/assets/models/rin.inp").unwrap(), [""; 0]);

        let model = r#"{ "Version": 3, "FileReferences": {
            "Moc": "rin.moc3", "Textures": ["2048/a.png"], "DisplayInfo": "rin.cdi3.json",
            "Expressions": [{ "Name": "Smile", "File": "faces/smile.exp3.json" }],
            "Motions": { "Idle": [{ "File": "idle.motion3.json", "Sound": "hello.wav" }] } } }"#;
        write(folder.path(), "live/Rin v2.model3.json", model);
        for file in [
            "rin.moc3",
            "2048/a.png",
            "rin.cdi3.json",
            "faces/smile.exp3.json",
        ] {
            write(folder.path(), &format!("live/{file}"), file);
        }
        let error = take("live/Rin v2.model3.json").unwrap_err().to_string();
        assert!(error.contains("“idle.motion3.json”"), "{error}");
        assert!(!root.join("assets/models/rin").exists(), "all or nothing");
        write(folder.path(), "live/idle.motion3.json", "{}");
        assert_eq!(take("live/Rin v2.model3.json").unwrap().len(), 7);
        assert!(
            card().contains("assets/models/rin/Rin v2.model3.json"),
            "{}",
            card()
        );
        assert!(root.join("assets/models/rin/2048/a.png").is_file());

        write(
            folder.path(),
            "spine/rin.json",
            r#"{ "skeleton": { "spine": "4.2" } }"#,
        );
        let atlas = "rin.png\nsize:8,8\nhead\nbounds:0,0,8,8\n\nrin_2.png\nsize:8,8\n";
        write(folder.path(), "spine/rin.atlas", atlas);
        write(folder.path(), "spine/rin.png", "1");
        write(folder.path(), "spine/rin_2.png", "2");
        assert_eq!(take("spine/rin.json").unwrap().len(), 5);

        write(
            folder.path(),
            "live/bad.model3.json",
            r#"{ "FileReferences": { "Moc": "../rin.moc3" } }"#,
        );
        assert!(take("live/bad.model3.json").is_err());
        assert!(take("game/kuroko.json").is_err());
        assert!(
            take("spine/rin.atlas")
                .unwrap_err()
                .to_string()
                .contains("is no model")
        );
    }

    #[test]
    fn a_card_is_compared_with_its_model() {
        let folder = game(
            "poses: [stand, lean]\nmodel:\n  file: assets/models/rin.inp\n  idle: breath\n  \
             mouth: [Moth]\n  expressions:\n    normal: { skin: summer, parameters: { Blush: 1 } }\n",
        );
        let root = folder.path().join("game");
        write(&root, "assets/models/rin.inp", sample::doll());
        let mut game = Game::open(&root).unwrap();
        let found: Vec<_> = game.findings().into_iter().map(|one| one.message).collect();
        let expected = [
            "the model of `rin` has no motion `breath`",
            "the model of `rin` has no parameter `Moth`",
            "the model of `rin` has no skin `summer`",
            "the model of `rin` does nothing for the expression `smile`",
            "the model of `rin` does nothing for the pose `lean`",
        ];
        assert_eq!(found, expected);
        assert!(game.errors().is_empty(), "the story can be played");

        // It is read again once it is another one.
        write(&root, "assets/models/rin.inp", "nothing");
        let found = game.models.problems(&game.loaded.project);
        let [broken] = &found[..] else {
            panic!("{found:#?}")
        };
        assert!(broken.message.contains("cannot be shown"), "{broken}");
        let described = game
            .models
            .described(game.project().cast.get("rin").unwrap());
        let described = described.unwrap();
        assert!(described.has.is_none() && described.problem.is_some() && described.everywhere);
    }
}
