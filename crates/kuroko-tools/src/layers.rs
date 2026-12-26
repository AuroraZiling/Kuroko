//! Characters that are stacked from layers: read out of a PSD file, or put
//! together by hand.
//!
//! In a PSD file the names of folders say what is in them. Every layer in one
//! called `faces` is an expression, in `outfits` something to wear, in `poses`
//! a way to stand; `mouth` and `blink` have what moves while they speak and as
//! they blink. What else is shown is always there.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

use anyhow::{Context as _, anyhow, bail};
use kuroko_project::{
    AssetKind, Character, Dress, ExpressionSource, FaceSource, Layer, Project, PsdSource, When,
};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    cache, change, files, import,
    psd::{self, Piece, Psd, Rect},
};

/// What reading a PSD file did.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Drawn {
    /// Always true: what goes wrong is an error.
    pub ok: bool,
    /// Whose card it is.
    pub character: String,
    /// Whether they are new.
    pub new: bool,
    /// The files of the game that changed, the card among them.
    pub files: Vec<String>,
    /// The expressions of the file, as the game calls them.
    pub expressions: Vec<String>,
    /// The outfits of the file, as the game calls them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub outfits: Vec<String>,
    /// The poses of the file, as the game calls them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub poses: Vec<String>,
    /// Names of the card that the file no longer has.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub gone: Vec<String>,
    /// Layers of the card that are not from the file; they stay.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
    /// What of the file is not in the game, and why.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
}

/// What a name of a card is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Naming {
    /// A look of the face.
    Expression,
    /// Something to wear.
    Outfit,
    /// A way to stand.
    Pose,
}

impl Naming {
    /// What `word` names, such as `outfit`.
    pub fn of(word: &str) -> Option<Self> {
        Some(match word {
            "expression" => Self::Expression,
            "outfit" => Self::Outfit,
            "pose" => Self::Pose,
            _ => return None,
        })
    }

    fn word(self) -> &'static str {
        match self {
            Self::Expression => "expression",
            Self::Outfit => "outfit",
            Self::Pose => "pose",
        }
    }

    /// What stands for the name in the path of a picture.
    fn place(self) -> String {
        format!("{{{}}}", self.word())
    }
}

/// What the layers in a folder are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Folder {
    Names(Naming),
    Mouth,
    Blink,
}

impl Folder {
    fn of(name: &str) -> Option<Self> {
        let name = clean(name).to_lowercase();
        Some(match name.as_str() {
            "expression" | "expressions" | "face" | "faces" | "emotion" | "emotions" | "表情"
            | "表情差分" | "顔" | "脸" | "臉" => Self::Names(Naming::Expression),
            "outfit" | "outfits" | "clothes" | "clothing" | "costume" | "costumes" | "服"
            | "服装" | "服裝" | "衣装" | "衣服" => Self::Names(Naming::Outfit),
            "pose" | "poses" | "ポーズ" | "姿势" | "姿勢" => Self::Names(Naming::Pose),
            "mouth" | "mouths" | "口" | "口パク" | "嘴" => Self::Mouth,
            "blink" | "blinks" | "瞬き" | "まばたき" | "眨眼" => Self::Blink,
            _ => return None,
        })
    }
}

/// A name without the marks some programs show layers by.
fn clean(name: &str) -> &str {
    name.trim_start_matches(['*', '!']).trim()
}

/// What the usual face is called, where nobody called it `normal`.
const USUAL: [&str; 9] = [
    "neutral", "default", "usual", "plain", "通常", "普通", "默认", "預設", "真顔",
];

/// One layer of a card to be, with a picture for each name it has.
struct Slot {
    name: String,
    by: Option<Naming>,
    pictures: Vec<(String, Piece)>,
    when: When,
}

/// What a file has.
#[derive(Default)]
struct Found {
    slots: Vec<Slot>,
    /// By what they are for, in the order the file shows them.
    names: BTreeMap<Naming, Vec<String>>,
    mouth: Vec<Piece>,
    blink: Vec<Piece>,
    left_out: Vec<String>,
}

struct Walk<'a> {
    /// What the card calls layers of the file.
    known: &'a BTreeMap<String, String>,
    canvas: Rect,
    found: Found,
}

impl Walk<'_> {
    fn name(&self, layer: &psd::Layer) -> String {
        let name = clean(&layer.name);
        let slug = import::slug(name);
        let known = self.known.get(name).or_else(|| self.known.get(&slug));
        known.cloned().unwrap_or(slug)
    }

    /// Takes in layers from the bottom up that are there `when`.
    fn walk(&mut self, layers: &[psd::Layer], when: &When) {
        let mut plain = 0;
        for (i, layer) in layers.iter().enumerate() {
            let folder = layer.folder.as_ref();
            let Some((folder, inside)) = Folder::of(&layer.name).zip(folder) else {
                if !layer.visible {
                    let name = clean(&layer.name);
                    self.found.left_out.push(format!("`{name}` is hidden"));
                }
                self.lacks(layer);
                continue;
            };
            self.always(&layers[plain..i], when);
            plain = i + 1;
            // They are shown in the file from the top down.
            let from_top = inside.iter().rev().filter(|layer| layer.name != "-");
            match folder {
                Folder::Names(by) => self.names(by, inside, when),
                Folder::Mouth => self.found.mouth = from_top.filter_map(psd::Layer::draw).collect(),
                Folder::Blink => self.found.blink = from_top.filter_map(psd::Layer::draw).collect(),
            }
        }
        self.always(&layers[plain..], when);
    }

    /// Says that a layer looks different by itself.
    fn blends(&mut self, layer: &psd::Layer) {
        let name = clean(&layer.name);
        self.found.left_out.push(format!(
            "how `{name}` blends with what is under it, which is another picture here: merge the two"
        ));
    }

    /// Layers next to one another that are always there become one picture.
    fn always(&mut self, layers: &[psd::Layer], when: &When) {
        for (i, layer) in layers.iter().enumerate() {
            let under = !self.found.slots.is_empty();
            if under && layer.visible && layer.blends_beyond(i == 0) {
                self.blends(layer);
            }
        }
        let Some(picture) = psd::draw(layers).and_then(|picture| self.on_canvas(picture)) else {
            return;
        };
        let largest = layers
            .iter()
            .filter(|layer| layer.visible)
            .max_by_key(|layer| {
                let at = layer.draw().map(|piece| piece.at).unwrap_or_default();
                u64::from(at.width()) * u64::from(at.height())
            });
        let name = largest.map(|layer| import::slug(clean(&layer.name)));
        self.found.slots.push(Slot {
            name: name.unwrap_or_default(),
            by: None,
            pictures: vec![(String::new(), picture)],
            when: when.clone(),
        });
    }

    /// The layers of a folder of which one is there at a time.
    fn names(&mut self, by: Naming, layers: &[psd::Layer], when: &When) {
        let mut slot = Slot {
            name: match by {
                Naming::Expression => "face".to_owned(),
                by => by.word().to_owned(),
            },
            by: Some(by),
            pictures: Vec::new(),
            when: when.clone(),
        };
        let mut listed = Vec::new();
        for layer in layers {
            let name = self.name(layer);
            if name.is_empty() {
                let shown = &layer.name;
                self.found
                    .left_out
                    .push(format!("`{shown}` has no name to go by"));
                continue;
            }
            self.lacks(layer);
            listed.push((name.clone(), layer.visible));
            let inside = layer.folder.as_deref().unwrap_or_default();
            let deeper =
                |layer: &psd::Layer| layer.folder.is_some() && Folder::of(&layer.name).is_some();
            if inside.iter().any(deeper) {
                // It has faces or clothes of its own.
                let mut when = when.clone();
                match by {
                    Naming::Expression => &mut when.expression,
                    Naming::Outfit => &mut when.outfit,
                    Naming::Pose => &mut when.pose,
                }
                .push(name);
                self.walk(inside, &when);
                continue;
            }
            match layer.draw().and_then(|picture| self.on_canvas(picture)) {
                Some(picture) if slot.pictures.iter().all(|(known, _)| *known != name) => {
                    if layer.blends_beyond(true) {
                        self.blends(layer);
                    }
                    slot.pictures.push((name, picture));
                }
                Some(_) => {
                    let message = format!("there is a second `{name}`");
                    self.found.left_out.push(message);
                }
                None => {
                    // Nothing is drawn for it: it only takes something away.
                }
            }
        }
        let names = self.found.names.entry(by).or_default();
        // The one that is shown is the usual one: it comes first.
        listed.reverse();
        listed.sort_by_key(|(_, visible)| !visible);
        for (name, _) in listed {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        if !slot.pictures.is_empty() {
            self.found.slots.push(slot);
        }
    }

    /// The part of a picture that the file shows.
    fn on_canvas(&self, picture: Piece) -> Option<Piece> {
        let at = picture.at.within(&self.canvas);
        match at.is_empty() {
            true => None,
            false if at == picture.at => Some(picture),
            false => Some(picture.cut(at)),
        }
    }

    fn lacks(&mut self, layer: &psd::Layer) {
        if let Some(lacks) = layer.lacks.filter(|_| layer.visible) {
            let name = clean(&layer.name);
            self.found.left_out.push(format!(
                "`{name}` has {lacks} that only the program it was drawn in knows: merge it there"
            ));
        }
        for layer in layer.folder.iter().flatten() {
            self.lacks(layer);
        }
    }
}

/// Reads `psd` with the names the card has for its layers. Adds what the usual
/// face is called to those.
fn find(psd: &Psd, names: &mut BTreeMap<String, String>) -> Found {
    let canvas = Rect {
        left: 0,
        top: 0,
        right: psd.width as i32,
        bottom: psd.height as i32,
    };
    let look = |known: &BTreeMap<String, String>| {
        let mut walk = Walk {
            known,
            canvas,
            found: Found::default(),
        };
        walk.walk(&psd.layers, &When::default());
        walk.found
    };
    let found = look(names);
    let faces = found.names.get(&Naming::Expression);
    let usual = faces.filter(|faces| !faces.iter().any(|name| name == "normal"));
    let usual = usual.and_then(|faces| {
        let known = faces.iter().find(|name| USUAL.contains(&name.as_str()));
        known.or(faces.first()).cloned()
    });
    match usual {
        Some(usual) => {
            names.insert(usual, "normal".to_owned());
            look(names)
        }
        None => found,
    }
}

/// Makes the layers of the PSD file `from` those of a character of the game at
/// `root`: of the one with the id `id`, of the one the file is named after, or of
/// a new one. What the card says otherwise stays, and so do the names it has for
/// layers of the file.
pub fn import_psd(
    root: &Path,
    project: &Project,
    id: Option<&str>,
    from: &Path,
) -> anyhow::Result<Drawn> {
    let shown = from.file_name().unwrap_or_default().to_string_lossy();
    let bytes = fs::read(from).with_context(|| format!("cannot read “{shown}”"))?;
    let psd = psd::read(&bytes).with_context(|| format!("cannot read “{shown}”"))?;
    let named = import::key_of(from);
    let id = id.map_or(named, str::to_owned);
    if id.is_empty() {
        bail!("the character needs a name: “{shown}” has none");
    }
    let card = project.cast.get(&id);
    let mut names = card
        .and_then(|card| card.psd.as_ref())
        .map(|psd| psd.names.clone())
        .unwrap_or_default();
    let found = find(&psd, &mut names);
    if found.slots.is_empty() {
        bail!("“{shown}” has no layers that are shown");
    }

    let named = |by| found.names.get(&by).cloned().unwrap_or_default();
    let mut drawn = Drawn {
        ok: true,
        character: id.clone(),
        new: card.is_none(),
        expressions: named(Naming::Expression),
        outfits: named(Naming::Outfit),
        poses: named(Naming::Pose),
        left_out: found.left_out.clone(),
        ..Drawn::default()
    };
    if drawn.expressions.is_empty() {
        drawn.expressions.push("normal".to_owned());
    }
    let (layers, pictures) = place(&id, found.slots, &drawn);
    let whole = pictures
        .first()
        .map(|(_, piece)| piece.at)
        .unwrap_or_default();
    for (file, picture) in &pictures {
        write(root, file, picture, &mut drawn.files)?;
    }
    let mut steps = |what: &str, pieces: &[Piece]| -> anyhow::Result<Vec<String>> {
        let mut paths = Vec::new();
        for (i, piece) in pieces.iter().enumerate() {
            let file = format!("{}{what}/{}.png", folder(&id), i + 1);
            write(root, &file, &piece.cut(whole), &mut drawn.files)?;
            paths.push(file);
        }
        Ok(paths)
    };
    let (mouth, blink) = (steps("mouth", &found.mouth)?, steps("blink", &found.blink)?);

    let file = format!("characters/{id}.yaml");
    let source = PsdSource {
        file: beside(root, from),
        names,
    };
    let mut wanted: Vec<(Vec<&str>, Value)> = vec![(vec!["psd"], json!(source))];
    let with = |old: &[String], new: &[String]| -> Vec<String> {
        let added = new.iter().filter(|name| !old.contains(name));
        old.iter().chain(added).cloned().collect()
    };
    let (outfits, poses, old) = match card {
        Some(card) => (&card.outfits[..], &card.poses[..], &card.layers[..]),
        None => Default::default(),
    };
    wanted.push((vec!["outfits"], json!(with(outfits, &drawn.outfits))));
    wanted.push((vec!["poses"], json!(with(poses, &drawn.poses))));
    wanted.push((vec!["mouth"], json!(mouth)));
    wanted.push((vec!["blink"], json!(blink)));
    wanted.retain(|(_, value)| value.as_array().is_none_or(|all| !all.is_empty()));
    let (layers, others) = merge(old, layers);
    drawn.others = others;
    let expressions = drawn.expressions.clone();
    for name in &expressions {
        let now = card.and_then(|card| card.expressions.get(name));
        // One that has a picture of its own keeps it.
        if matches!(now, None | Some(ExpressionSource::Placeholder { .. })) {
            wanted.push((vec!["expressions", name], Value::Null));
        }
    }
    wanted.push((vec!["layers"], json!(layers)));
    if let Some(card) = card {
        let stacked = card.expressions.iter();
        let stacked = stacked.filter(|(_, source)| **source == ExpressionSource::Card);
        let gone = stacked
            .map(|(name, _)| name)
            .filter(|name| !expressions.contains(name));
        let lost = |old: &[String], new: &[String]| -> Vec<String> {
            let old = old
                .iter()
                .filter(|name| !new.is_empty() && !new.contains(name));
            old.cloned().collect()
        };
        drawn.gone = gone.cloned().collect();
        drawn.gone.extend(lost(&card.outfits, &drawn.outfits));
        drawn.gone.extend(lost(&card.poses, &drawn.poses));
    }

    let path = files::inside(root, &file).context("the card is not a file of the game")?;
    match card {
        Some(_) => {
            // The conditions of layers name expressions: they are made first.
            edit(&path, &file, |text| {
                wanted.iter().try_fold(text, |text, (path, value)| {
                    change::character(&text, path, Some(value))
                })
            })?;
        }
        None => {
            let name = from.file_stem().unwrap_or_default().to_string_lossy();
            files::write(&path, change::drawn_character(&id, &name, &wanted))?;
        }
    }
    drawn.files.push(file);
    Ok(drawn)
}

/// Where the pictures of a character are.
fn folder(id: &str) -> String {
    format!("{}{id}/", AssetKind::Sprite.directories()[0])
}

/// The layers of the card for `slots`, and the pictures by their files. The
/// first is as large as everything together.
fn place(id: &str, slots: Vec<Slot>, drawn: &Drawn) -> (Vec<Layer>, Vec<(String, Piece)>) {
    let pieces = slots.iter().flat_map(|slot| &slot.pictures);
    let whole = pieces.fold(Rect::default(), |all, (_, piece)| all.with(&piece.at));
    let (mut layers, mut pictures) = (Vec::new(), Vec::new());
    let mut taken = BTreeSet::new();
    // Until one is always there, any of them can be the lowest.
    let mut lowest = true;
    for slot in slots {
        let Slot {
            name,
            by,
            pictures: pieces,
            mut when,
        } = slot;
        let mut path = folder(id);
        for name in when.pose.iter().chain(&when.outfit).chain(&when.expression) {
            path += &format!("{name}/");
        }
        let name = match name.is_empty() {
            true => "layer".to_owned(),
            false => name,
        };
        let mut free = format!("{path}{name}");
        let mut count = 2;
        while !taken.insert(free.clone()) {
            free = format!("{path}{name}_{count}");
            count += 1;
        }
        let image = match by {
            Some(by) => format!("{free}/{}.png", by.place()),
            None => format!("{free}.png"),
        };
        if let Some(by) = by {
            let (all, one_of) = match by {
                Naming::Expression => (&drawn.expressions, &mut when.expression),
                Naming::Outfit => (&drawn.outfits, &mut when.outfit),
                Naming::Pose => (&drawn.poses, &mut when.pose),
            };
            let has = |name: &&String| pieces.iter().any(|(known, _)| known == *name);
            if !all.iter().all(|name| has(&name)) {
                *one_of = all.iter().filter(has).cloned().collect();
            }
        }
        let at = match lowest {
            true => whole,
            false => (pieces.iter()).fold(Rect::default(), |all, (_, piece)| all.with(&piece.at)),
        };
        let offset =
            (!layers.is_empty() && at != whole).then(|| (at.left - whole.left, at.top - whole.top));
        lowest &= !when.is_always();
        for (name, piece) in pieces {
            let file = match by {
                Some(by) => image.replace(&by.place(), &name),
                None => image.clone(),
            };
            pictures.push((file, piece.cut(at)));
        }
        layers.push(Layer {
            image,
            offset,
            when,
        });
    }
    (layers, pictures)
}

/// `new` in the place of `old`: what a card says about when a layer is there
/// stays, and so do layers that are not in `new`, whose files come second.
fn merge(old: &[Layer], new: Vec<Layer>) -> (Vec<Layer>, Vec<String>) {
    let mut layers = old.to_vec();
    let others = old.iter().map(|layer| &layer.image);
    let others = others.filter(|image| new.iter().all(|layer| layer.image != **image));
    let others = others.cloned().collect();
    let mut last = None;
    for layer in new {
        let known = layers.iter().position(|old| old.image == layer.image);
        last = Some(match known {
            Some(i) => {
                layers[i].offset = layer.offset;
                if layers[i].when.is_always() {
                    layers[i].when = layer.when;
                }
                i
            }
            None => {
                let i = last.map_or(0, |last| last + 1);
                layers.insert(i, layer);
                i
            }
        });
    }
    (layers, others)
}

fn write(root: &Path, file: &str, piece: &Piece, changed: &mut Vec<String>) -> anyhow::Result<()> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    piece.pixels.write_to(&mut bytes, image::ImageFormat::Png)?;
    let bytes = bytes.into_inner();
    let path = files::inside(root, file);
    let path = path.ok_or_else(|| anyhow!("`{file}` is not a file of the game"))?;
    if fs::read(&path).is_ok_and(|there| there == bytes) {
        return Ok(());
    }
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    import::retire(root, AssetKind::Sprite, stem)?;
    files::write(&path, bytes)?;
    changed.push(file.to_owned());
    Ok(())
}

/// Where `file` is, for a card in the project at `root` that others open too:
/// from there where it is near, and only its name where it is not.
fn beside(root: &Path, file: &Path) -> String {
    let real = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let (root, file) = (real(root), real(file));
    for (up, folder) in root.ancestors().take(3).enumerate() {
        // The folder of all the projects says too much about somebody's disk.
        if let Ok(inside) = file.strip_prefix(folder)
            && (up == 0 || inside.components().count() <= 3)
        {
            return "../".repeat(up) + &files::slashes(inside);
        }
    }
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// Changes the card at `path` line by line, with the line ends it has.
pub(crate) fn edit(
    path: &Path,
    file: &str,
    change: impl FnOnce(String) -> Result<String, String>,
) -> anyhow::Result<()> {
    let text = fs::read_to_string(path).with_context(|| format!("cannot read `{file}`"))?;
    let edited = change(text.replace("\r\n", "\n"));
    let edited = edited.map_err(|error| anyhow!("{file}: {error}"))?;
    let edited = match text.contains("\r\n") {
        true => edited.replace('\n', "\r\n"),
        false => edited,
    };
    files::write_changed(path, edited)
}

/// How somebody looks: an expression, in what they wear and as they stand.
#[derive(Debug, Clone, Copy)]
pub struct Look<'a> {
    /// The expression.
    pub expression: &'a str,
    /// The rest.
    pub dress: Dress<'a>,
}

fn character<'a>(project: &'a Project, id: &str) -> anyhow::Result<&'a Character> {
    let card = project.cast.get(id);
    card.ok_or_else(|| anyhow!("the game has no character `{id}`"))
}

/// Copies pictures in as layers of the character `id`, and returns the layers
/// for the card. One of another size than the lowest layer lies in its middle.
pub fn add(root: &Path, project: &Project, id: &str, from: &[&Path]) -> anyhow::Result<Vec<Layer>> {
    let card = character(project, id)?;
    let size = |file: &str| image::image_dimensions(root.join(file)).ok();
    let usual = Look {
        expression: card.default_expression().unwrap_or("normal"),
        dress: Dress::default(),
    };
    let lowest = card.layers.first();
    let mut whole = lowest.and_then(|layer| size(&file_of(card, &layer.image, usual)));
    let mut layers = Vec::new();
    for from in from {
        let name = import::key_of(from);
        let mut key = format!("{}{name}.png", folder(id));
        let mut count = 2;
        // One of the same name is another layer.
        let there = |key: &str| {
            let stem = key.trim_end_matches(".png");
            let extensions = AssetKind::Sprite.extensions().iter();
            let mut files = extensions.map(|extension| root.join(format!("{stem}.{extension}")));
            files.any(|file| file.is_file())
        };
        while there(&key) {
            key = format!("{}{name}_{count}.png", folder(id));
            count += 1;
        }
        let image = import::import(root, AssetKind::Sprite, &key, from)?;
        let own = size(&image);
        let offset = own.zip(whole).filter(|(own, whole)| own != whole);
        let middle = |own: u32, whole: u32| (i64::from(whole) - i64::from(own)) as i32 / 2;
        layers.push(Layer {
            image,
            offset: offset.map(|(own, whole)| (middle(own.0, whole.0), middle(own.1, whole.1))),
            ..Layer::default()
        });
        whole = whole.or(own);
    }
    Ok(layers)
}

/// Makes `from` the picture `layer` has while the character `id` looks like
/// this.
pub fn replace(
    root: &Path,
    project: &Project,
    id: &str,
    layer: &Layer,
    look: Look<'_>,
    from: &Path,
) -> anyhow::Result<()> {
    let file = file_of(character(project, id)?, &layer.image, look);
    import::import_as(root, &file, from)
}

fn file_of(card: &Character, path: &str, look: Look<'_>) -> String {
    card.picture(path, look.dress)
        .replace(&Naming::Expression.place(), look.expression)
}

/// `layer` with a picture for each name of `by`, or one for all. The picture it
/// has while they look like this becomes the one for that.
pub fn vary(
    root: &Path,
    project: &Project,
    id: &str,
    layer: &Layer,
    by: &[Naming],
    look: Look<'_>,
) -> anyhow::Result<Layer> {
    let card = character(project, id)?;
    let (stem, extension) = layer
        .image
        .rsplit_once('.')
        .unwrap_or((&layer.image, "png"));
    let places = [Naming::Outfit, Naming::Pose, Naming::Expression];
    let kept: Vec<_> = stem
        .split('/')
        .map(|part| {
            places
                .iter()
                .fold(part.to_owned(), |part, by| part.replace(&by.place(), ""))
        })
        .map(|part| part.trim_matches('_').to_owned())
        .filter(|part| !part.is_empty())
        .collect();
    let mut image = kept.join("/");
    if kept.len() <= 3 {
        // It was the names alone that told it from other files.
        image += "/layer";
    }
    let varied: String = places
        .iter()
        .filter(|place| by.contains(place))
        .map(|place| format!("/{}", place.place()))
        .collect();
    // Another layer may have the pictures of that name.
    let others = card
        .layers
        .iter()
        .filter(|other| other.image != layer.image);
    let others: BTreeSet<_> = others
        .flat_map(|other| all_of(card, &other.image))
        .collect();
    let taken = |base: &str| {
        let image = format!("{base}{varied}.{extension}");
        image != layer.image && !others.is_disjoint(&all_of(card, &image))
    };
    let numbered = (2..).map(|count| format!("{image}_{count}"));
    let mut names = std::iter::once(image.clone()).chain(numbered);
    let image = names.find(|base| !taken(base)).unwrap_or(image) + &varied + "." + extension;
    let (old, new) = (
        file_of(card, &layer.image, look),
        file_of(card, &image, look),
    );
    let there = files::inside(root, &old).filter(|file| file.is_file());
    if let Some(there) = there.filter(|_| old != new) {
        import::import_as(root, &new, &there)?;
        if !layer.image.contains('{') {
            // It is the same picture at another place, unless something else is drawn with it too.
            let whose = |layer: &&Layer| layer.image == old;
            let shared = card.layers.iter().filter(whose).count() > 1
                || used(project, id, None).contains(stem_of(&old));
            if !shared {
                let kept = cache::recovered(root, &old)?;
                files::rename(&there, &kept)?;
            }
        }
    }
    Ok(Layer {
        image,
        ..layer.clone()
    })
}

/// Gives an expression, an outfit or a pose of the character `id` another name:
/// in their card and in the names of its pictures. Returns the files that
/// changed. Scenes keep what they say.
pub fn rename(
    root: &Path,
    project: &Project,
    id: &str,
    what: Naming,
    from: &str,
    to: &str,
) -> anyhow::Result<Vec<String>> {
    let card = character(project, id)?;
    let known = |name: &str| match what {
        Naming::Expression => card.expressions.contains_key(name),
        Naming::Outfit => card.outfits.iter().any(|known| known == name),
        Naming::Pose => card.poses.iter().any(|known| known == name),
    };
    let word = what.word();
    if !known(from) {
        bail!("`{id}` has no {word} `{from}`");
    }
    if known(to) {
        bail!("`{id}` has {word} `{to}` already");
    }
    if import::slug(to) != to {
        bail!("`{to}` is no name for an {word}: use lower case letters, digits, `_` and `-`");
    }

    // The files are named anew before the card: one that cannot be leaves it
    // as it was.
    let mut moves = BTreeMap::new();
    for (path, of) in paths(card) {
        let faces = card.expressions.keys().map(String::as_str);
        for face in faces.filter(|face| of.is_none_or(|of| of == *face)) {
            for dress in card.dresses() {
                let other = |by, name: Option<&'_ str>| match what == by && name == Some(from) {
                    true => Some(to.to_owned()),
                    false => name.map(str::to_owned),
                };
                let (outfit, pose) = (
                    other(Naming::Outfit, dress.outfit),
                    other(Naming::Pose, dress.pose),
                );
                let face_then = other(Naming::Expression, Some(face)).unwrap_or_default();
                let dress_then = Dress {
                    outfit: outfit.as_deref(),
                    pose: pose.as_deref(),
                };
                let file = |expression, dress| file_of(card, path, Look { expression, dress });
                let (now, then) = (file(face, dress), file(&face_then, dress_then));
                if now != then {
                    moves.insert(now, then);
                }
            }
        }
    }
    let expression = (what == Naming::Expression).then_some(from);
    let mut elsewhere = used(project, id, expression);
    elsewhere.retain(|file| !moves.keys().any(|now| stem_of(now) == file));
    if let Some(then) = moves
        .values()
        .find(|then| elsewhere.contains(stem_of(then)))
    {
        bail!("`{then}` is the picture of something else");
    }
    let mut changed = Vec::new();
    for (now, then) in moves {
        let place = |file: &str| {
            files::inside(root, file).ok_or_else(|| anyhow!("`{file}` is not a file of the game"))
        };
        let (now, to) = (place(&now)?, place(&then)?);
        if now.is_file() {
            if let Some(folder) = to.parent() {
                fs::create_dir_all(folder)?;
            }
            let stem = then.rsplit_once('.').map_or(&*then, |(stem, _)| stem);
            import::retire(root, AssetKind::Sprite, stem)?;
            files::rename(&now, &to)?;
            changed.push(then);
        }
    }

    let file = format!("characters/{id}.yaml");
    let path = files::inside(root, &file).context("the card is not a file of the game")?;
    let renamed = |names: &[String]| -> Vec<String> {
        let names = names.iter();
        let names = names.map(|name| if name == from { to } else { name });
        names.map(str::to_owned).collect()
    };
    let in_layers = |layers: &[Layer]| -> Option<Vec<Layer>> {
        let mut layers = layers.to_vec();
        for layer in &mut layers {
            let names = match what {
                Naming::Expression => &mut layer.when.expression,
                Naming::Outfit => &mut layer.when.outfit,
                Naming::Pose => &mut layer.when.pose,
            };
            *names = renamed(names);
        }
        Some(layers)
    };
    edit(&path, &file, |mut text| {
        let set = |text: String, path: &[&str], value: Value| {
            change::character(&text, path, Some(&value))
        };
        match what {
            Naming::Expression => text = change::rename_expression(&text, from, to)?,
            Naming::Outfit => text = set(text, &["outfits"], json!(renamed(&card.outfits)))?,
            Naming::Pose => text = set(text, &["poses"], json!(renamed(&card.poses)))?,
        }
        if let Some(layers) = in_layers(&card.layers).filter(|layers| *layers != card.layers) {
            text = set(text, &["layers"], json!(layers))?;
        }
        for (key, source) in &card.expressions {
            let ExpressionSource::Layers { layers } = source else {
                continue;
            };
            let key = if what == Naming::Expression && key == from {
                to
            } else {
                key
            };
            if let Some(new) = in_layers(layers).filter(|new| new != layers) {
                text = set(text, &["expressions", key, "layers"], json!(new))?;
            }
        }
        if let Some(model) = &card.model {
            let (looks, all) = match what {
                Naming::Expression => ("expressions", &model.expressions),
                Naming::Outfit => ("outfits", &model.outfits),
                Naming::Pose => ("poses", &model.poses),
            };
            if let Some(look) = all.get(from) {
                text = set(text, &["model", looks, to], json!(look))?;
                text = change::character(&text, &["model", looks, from], None)?;
            }
        }
        if let Some(psd) = &card.psd {
            let mut names = psd.names.clone();
            let mut found = false;
            for name in names.values_mut().filter(|name| *name == from) {
                to.clone_into(name);
                found = true;
            }
            if !found {
                names.insert(from.to_owned(), to.to_owned());
            }
            text = set(
                text,
                &["psd"],
                json!(PsdSource {
                    names,
                    ..psd.clone()
                }),
            )?;
        }
        Ok(text)
    })?;
    changed.push(file);
    Ok(changed)
}

/// A file without its format: a picture is found in any.
fn stem_of(file: &str) -> &str {
    file.rsplit_once('.').map_or(file, |(stem, _)| stem)
}

/// Every file `path` of a card can be, without the formats.
fn all_of(card: &Character, path: &str) -> BTreeSet<String> {
    let faces = card.expressions.keys().map(String::as_str);
    let looks = faces.chain([""]).flat_map(|expression| {
        let dresses = card.dresses();
        dresses.map(move |dress| Look { expression, dress })
    });
    looks
        .map(|look| stem_of(&file_of(card, path, look)).to_owned())
        .collect()
}

/// The pictures of the cast, without their formats. With `but` those are left out
/// that only this expression of the character `id` has, and without it those
/// that only their layers have.
fn used(project: &Project, id: &str, but: Option<&str>) -> BTreeSet<String> {
    let mut used = BTreeSet::new();
    for card in project.cast.iter() {
        for (path, of) in paths(card) {
            let own = card.id == id
                && match but {
                    Some(expression) => of == Some(expression),
                    None => of.is_none(),
                };
            if !own {
                used.extend(all_of(card, path));
            }
        }
    }
    used
}

/// `place`, a path without a format as cards have them, or the first with a
/// number that is not what something else than this expression is drawn with.
pub(crate) fn free(project: &Project, id: &str, expression: &str, place: &str) -> String {
    let used = used(project, id, Some(expression));
    let card = project.cast.get(id);
    let taken = |place: &str| match card {
        Some(card) => !used.is_disjoint(&all_of(card, &format!("{place}.png"))),
        None => used.contains(place),
    };
    let numbered = (2..).map(|count| format!("{place}_{count}"));
    let mut places = std::iter::once(place.to_owned()).chain(numbered);
    places
        .find(|place| !taken(place))
        .unwrap_or_else(|| place.to_owned())
}

/// Every path of a picture in a card, and whose it is where it is only for one
/// expression.
fn paths(card: &Character) -> Vec<(&str, Option<&str>)> {
    let shared = card.layers.iter().map(|layer| layer.image.as_str());
    let steps = card.mouth.iter().chain(&card.blink).map(String::as_str);
    let face = match &card.face {
        Some(FaceSource::Picture(path)) => Some(path.as_str()),
        _ => None,
    };
    let shared = shared.chain(steps).chain(face).map(|path| (path, None));
    let own = card.expressions.iter().flat_map(|(key, source)| {
        let paths = source.paths().into_iter();
        paths.map(move |path| (path, Some(key.as_str())))
    });
    shared.chain(own).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::psd::sample::{Layer, file, folder as group, hidden, paint};

    const SKIN: [u8; 4] = [240, 200, 180, 255];

    fn game() -> tempfile::TempDir {
        let game = tempfile::tempdir().expect("a folder");
        let write = |file: &str, text: &str| files::write(&game.path().join(file), text);
        let manifest = r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#;
        write("kuroko.json", manifest).expect("written");
        write(
            "scenes/a.scene.md",
            "---\nid: a\ntitle: A\n---\n\n## start\n\n@show rin\n@ending x\n",
        )
        .expect("written");
        game
    }

    fn open(game: &Path) -> Project {
        crate::Game::open(game).expect("a game").loaded.project
    }

    fn drawing(smile: &'static str, extra: bool) -> Vec<u8> {
        let mut faces = vec![
            hidden(paint(smile, [32, 12, 20, 6], [200, 0, 0, 255])),
            paint("通常", [30, 10, 20, 6], [0, 0, 0, 255]),
        ];
        if extra {
            faces.push(hidden(paint("Sad", [30, 14, 8, 4], [0, 0, 90, 255])));
        }
        let layers = vec![
            paint("Hair back", [20, 0, 40, 40], [80, 40, 20, 255]),
            paint("Body", [25, 5, 30, 90], SKIN),
            hidden(paint("Sketch", [0, 0, 80, 100], [9, 9, 9, 255])),
            group(
                "Outfits",
                vec![
                    hidden(paint("Uniform", [22, 40, 36, 50], [20, 20, 90, 255])),
                    paint("Casual", [24, 40, 32, 44], [90, 160, 90, 255]),
                ],
            ),
            group("*表情", faces),
            group("Blink", vec![hidden(paint("1", [30, 10, 20, 2], SKIN))]),
        ];
        file((80, 100), &layers, 1)
    }

    #[test]
    fn what_blends_with_another_picture_is_said() {
        let game = game();
        let from = game.path().join("Rin.psd");
        let multiplied = |layer| Layer {
            blend: b"mul ",
            ..layer
        };
        let body = || paint("Body", [0, 0, 9, 9], SKIN);
        let blush = || multiplied(paint("Blush", [2, 2, 3, 3], [255, 0, 0, 255]));
        // In one picture with the body it is as it was drawn.
        let layers = [
            body(),
            multiplied(paint("Shade", [0, 5, 9, 4], SKIN)),
            group("Faces", vec![blush()]),
        ];
        files::write(&from, file((9, 9), &layers, 1)).expect("written");
        let drawn = import_psd(game.path(), &open(game.path()), None, &from).expect("a character");
        let [blends] = &drawn.left_out[..] else {
            panic!("{:?}", drawn.left_out)
        };
        assert!(blends.contains("`Blush` blends"), "{blends}");
    }

    #[test]
    fn a_drawing_becomes_a_character_and_keeps_its_names() {
        let game = game();
        let game = game.path();
        let from = game.join("art/Rin.psd");
        files::write(&from, drawing("笑顔", false)).expect("written");
        let drawn = import_psd(game, &open(game), None, &from).expect("a character");
        assert_eq!((drawn.character.as_str(), drawn.new), ("rin", true));
        assert_eq!(drawn.expressions, ["normal", "笑顔"]);
        assert_eq!(drawn.outfits, ["casual", "uniform"]);
        assert_eq!(drawn.left_out, ["`Sketch` is hidden"]);
        let card = fs::read_to_string(game.join("characters/rin.yaml")).expect("a card");
        assert_eq!(
            card,
            r##"id: "rin"
name: "Rin"
theme_color: "#fb7185"
outfits: ["casual", "uniform"]
blink: ["assets/chars/rin/blink/1.png"]
psd:
  file: "art/Rin.psd"
  names:
    通常: "normal"
layers:
  - assets/chars/rin/body.png
  - image: assets/chars/rin/outfit/{outfit}.png
    offset: [2, 40]
  - image: assets/chars/rin/face/{expression}.png
    offset: [10, 10]
expressions:
  normal:
  笑顔:
"##
        );
        let project = open(game);
        let dress = Dress {
            outfit: Some("uniform"),
            pose: None,
        };
        let sprite = project.sprite("rin", "笑顔", dress).expect("a sprite");
        assert_eq!(
            sprite.layers,
            [
                "assets/chars/rin/body.png",
                "assets/chars/rin/outfit/uniform.png",
                "assets/chars/rin/face/笑顔.png",
            ]
        );
        assert_eq!(sprite.offsets, [None, Some((2, 40)), Some((10, 10))]);
        assert!(sprite.missing.is_empty());
        let size = |file: &str| image::image_dimensions(game.join(file)).expect("a picture");
        // From the left of the hair to its right, and from its top to the feet.
        assert_eq!(size(&sprite.layers[0]), (40, 95));
        assert_eq!(size(&sprite.layers[2]), (22, 8));
        assert_eq!(size(&sprite.blink[0]), (40, 95));

        // They get another name and a layer of their own; the file changes.
        let look = rename(game, &project, "rin", Naming::Expression, "笑顔", "smile");
        assert_eq!(
            look.expect("renamed"),
            ["assets/chars/rin/face/smile.png", "characters/rin.yaml"]
        );
        let path = game.join("characters/rin.yaml");
        let card = fs::read_to_string(&path).expect("a card");
        let card = card.replace("name: \"Rin\"", "name: Rin # short").replace(
            "    offset: [2, 40]\n",
            "    offset: [2, 40]\n    when: { expression: [normal, smile] }\n  - assets/chars/rin/hat.png\n",
        );
        files::write(&path, card).expect("written");
        files::write(&from, drawing("笑顔", true)).expect("written");
        let drawn = import_psd(game, &open(game), Some("rin"), &from).expect("a character");
        assert!(!drawn.new && drawn.gone.is_empty());
        assert_eq!(drawn.expressions, ["normal", "sad", "smile"]);
        assert_eq!(drawn.others, ["assets/chars/rin/hat.png"]);
        let card = fs::read_to_string(&path).expect("a card");
        assert!(card.contains("name: Rin # short\n"), "{card}");
        assert!(
            card.contains("when: { expression: [normal, smile] }\n  - assets/chars/rin/hat.png\n"),
            "{card}"
        );
        assert!(card.contains("  smile:\n  sad:\n"), "{card}");
        assert!(
            !drawn.files.iter().any(|file| file.contains("body")),
            "{:?}",
            drawn.files
        );
        assert!(!game.join("assets/chars/rin/face/笑顔.png").exists());
    }

    #[test]
    fn poses_have_bodies_and_faces_of_their_own() {
        let game = game();
        let game = game.path();
        let pose = |name, x, faces: &[&'static str]| {
            let faces = faces.iter().map(|face| paint(face, [x, 0, 10, 10], SKIN));
            group(
                name,
                vec![
                    paint("Body", [x, 0, 20, 50], SKIN),
                    group("Faces", faces.collect()),
                ],
            )
        };
        let poses = vec![
            pose("Front", 10, &["normal", "smile"]),
            hidden(pose("Side", 40, &["normal"])),
        ];
        let from = game.join("Haru.psd");
        files::write(&from, file((80, 60), &[group("Poses", poses)], 0)).expect("written");
        let drawn = import_psd(game, &open(game), None, &from).expect("a character");
        assert_eq!(drawn.poses, ["front", "side"]);
        let project = open(game);
        let faces = |pose, expression| {
            let dress = Dress {
                pose: Some(pose),
                outfit: None,
            };
            let sprite = project.sprite("haru", expression, dress);
            sprite.expect("a sprite").layers
        };
        assert_eq!(
            faces("front", "smile"),
            [
                "assets/chars/haru/front/body.png",
                "assets/chars/haru/front/face/smile.png"
            ]
        );
        assert_eq!(faces("side", "smile"), ["assets/chars/haru/side/body.png"]);
        // Whichever is the lowest is as large as both.
        let size = |file: &str| image::image_dimensions(game.join(file)).expect("a picture");
        assert_eq!(size("assets/chars/haru/side/body.png"), (50, 50));
        let report = kuroko_project::check(&crate::Game::open(game).expect("a game").loaded);
        let wrong: Vec<_> = report
            .diagnostics
            .iter()
            .filter(|one| one.file.contains("haru"))
            .collect();
        assert!(wrong.is_empty(), "{wrong:?}");
    }

    #[test]
    fn a_layer_gets_a_picture_for_each_outfit() {
        let game = game();
        let game = game.path();
        let card = "id: rin\nname: Rin\noutfits: [casual, uniform]\nlayers:\n  - assets/chars/rin/body.png\n  - assets/chars/rin/dress.png\nexpressions:\n  normal:\n";
        files::write(&game.join("characters/rin.yaml"), card).expect("written");
        for (file, color) in [("assets/chars/rin/dress.png", 1), ("new.png", 2)] {
            let path = game.join(file);
            fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            let picture = image::RgbaImage::from_pixel(2, 2, image::Rgba([color, 0, 0, 255]));
            picture.save(path).expect("saved");
        }
        let project = open(game);
        let layer = &project.cast.get("rin").expect("a card").layers[1];
        let look = |outfit| Look {
            expression: "normal",
            dress: Dress {
                outfit: Some(outfit),
                pose: None,
            },
        };
        let layer = vary(
            game,
            &project,
            "rin",
            layer,
            &[Naming::Outfit],
            look("casual"),
        );
        let layer = layer.expect("varied");
        assert_eq!(layer.image, "assets/chars/rin/dress/{outfit}.png");
        let new = game.join("new.png");
        replace(game, &project, "rin", &layer, look("uniform"), &new).expect("replaced");
        let red = |file: &str| {
            let file = game.join("assets/chars/rin/dress").join(file);
            image::open(file)
                .expect("a picture")
                .to_rgba8()
                .get_pixel(0, 0)
                .0[0]
        };
        assert_eq!((red("casual.png"), red("uniform.png")), (1, 2));
        assert!(!game.join("assets/chars/rin/dress.png").exists());
        let added = add(game, &open(game), "rin", &[&new, &new]).expect("added");
        assert_eq!(added[0].image, "assets/chars/rin/new.png");
        assert_eq!(added[1].image, "assets/chars/rin/new_2.png");
    }

    /// A game with somebody who has these layers and expressions, and the pictures as texts.
    fn drawn(card: &str, pictures: &[&str]) -> tempfile::TempDir {
        let game = game();
        let write = |file: &str, text: &str| files::write(&game.path().join(file), text);
        write("characters/rin.yaml", card).expect("written");
        for file in pictures {
            write(file, file).expect("written");
        }
        game
    }

    #[test]
    fn a_varied_layer_leaves_the_pictures_of_another_alone() {
        let other = "assets/chars/rin/body/casual.png";
        let card = "id: rin\nname: Rin\noutfits: [casual, uniform]\nlayers:\n  - assets/chars/rin/body/{outfit}.png\n  - assets/chars/rin/body.png\nexpressions:\n  normal:\n";
        let game = drawn(card, &[other, "assets/chars/rin/body.png"]);
        let game = game.path();
        let project = open(game);
        let layer = &project.cast.get("rin").expect("a card").layers[1];
        let look = Look {
            expression: "normal",
            dress: Dress::default(),
        };
        let varied = vary(game, &project, "rin", layer, &[Naming::Outfit], look).expect("varied");
        assert_eq!(varied.image, "assets/chars/rin/body_2/{outfit}.png");
        let read = |file: &str| fs::read_to_string(game.join(file)).expect("a picture");
        assert_eq!(read(other), other);
        assert_eq!(
            read("assets/chars/rin/body_2/casual.png"),
            "assets/chars/rin/body.png"
        );
    }

    #[test]
    fn a_picture_that_something_else_is_drawn_with_stays_where_it_is() {
        let shared = "assets/chars/rin/dress.png";
        let card = "id: rin\nname: Rin\noutfits: [casual, uniform]\nlayers:\n  - assets/chars/rin/dress.png\nexpressions:\n  normal:\n  far: assets/chars/rin/dress.png\n";
        let game = drawn(card, &[shared]);
        let game = game.path();
        let project = open(game);
        let layer = &project.cast.get("rin").expect("a card").layers[0];
        let look = Look {
            expression: "normal",
            dress: Dress::default(),
        };
        vary(game, &project, "rin", layer, &[Naming::Outfit], look).expect("varied");
        assert!(game.join(shared).is_file());
        assert!(game.join("assets/chars/rin/dress/casual.png").is_file());
    }

    #[test]
    fn another_name_takes_no_picture_of_something_else() {
        let smile = "assets/chars/rin/smile.png";
        let card = "id: rin\nname: Rin\nexpressions:\n  happy: assets/chars/rin/smile.png\n  tired: \"assets/chars/rin/{expression}.png\"\n";
        let game = drawn(card, &[smile, "assets/chars/rin/tired.png"]);
        let game = game.path();
        let project = open(game);
        let from = game.join("new.png");
        files::write(&from, "new").expect("written");
        // The picture for a new smile goes beside the one that `happy` is drawn with.
        let picture = import::expression(game, &project, ("rin", "smile"), Dress::default(), &from);
        assert_eq!(picture.expect("a picture"), "assets/chars/rin/smile_2.png");
        assert_eq!(
            fs::read_to_string(game.join(smile)).expect("a picture"),
            smile
        );
        let expression = Naming::Expression;
        let error = rename(game, &project, "rin", expression, "tired", "smile");
        let error = error.expect_err("it is taken").to_string();
        assert!(error.contains("something else"), "{error}");
        assert_eq!(
            fs::read_to_string(game.join(smile)).expect("a picture"),
            smile
        );
        assert!(rename(game, &project, "rin", expression, "tired", "happy").is_err());
        rename(game, &project, "rin", expression, "tired", "worn").expect("renamed");
    }
}
