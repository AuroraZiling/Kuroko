//! The assets of an export: which of them go along, and in what form.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use anyhow::Context as _;
use kuroko_files::{ARCHIVE, Archive};
use kuroko_project::{AssetKind, Project};
use serde::Serialize;

use crate::{
    Game, Progress, files,
    pictures::{self, Room},
};

/// The folder of a game's assets.
const FOLDER: &str = "assets/";

/// What the assets of a kind weigh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct KindSize {
    /// The kind, or `other`.
    pub kind: &'static str,
    /// How many files there are.
    pub files: usize,
    /// Their size in the export.
    pub bytes: u64,
    /// Their size in the project.
    pub before: u64,
}

/// One that goes along.
#[derive(Debug)]
struct Asset {
    /// The file with its content.
    source: PathBuf,
    kind: Option<AssetKind>,
    bytes: u64,
    /// Its size in the project.
    before: u64,
}

/// The assets that go along.
#[derive(Debug, Default)]
pub(crate) struct Assets {
    /// By their paths in the project.
    files: BTreeMap<String, Asset>,
    /// The names of those that have another one in the export.
    pub(crate) stored: BTreeMap<String, String>,
    /// Those that nothing uses.
    pub(crate) left_out: Vec<String>,
}

impl Assets {
    /// Finds the assets of the game in `dir`. Pictures that get smaller are
    /// written into the folder `work`.
    pub(crate) fn gather(
        progress: Progress<'_>,
        game: &Game,
        dir: &Path,
        work: &Path,
    ) -> anyhow::Result<Self> {
        let project = game.project();
        let settings = &project.manifest.export;
        let named = Named::read(project, dir)?;
        let mut assets = Self::default();
        let mut all: Vec<(String, Option<AssetKind>)> = Vec::new();
        for file in project.asset_files() {
            if !file.starts_with(FOLDER) {
                continue;
            }
            let uses = game.report.files.get(file);
            if uses.is_none() && !settings.keeps(file) && !named.has(file) {
                assets.left_out.push(file.to_owned());
                continue;
            }
            let kind = uses.and_then(|kinds| kinds.first().copied());
            all.push((file.to_owned(), kind));
        }

        // Only pictures of which nobody counts the pixels.
        let stage = &project.manifest.stage;
        let room = Room::of_stage(stage.width, stage.height);
        let Room::Stage(_, height) = room else {
            unreachable!("a stage has two sides")
        };
        let room = |file: &str| {
            let kinds = game.report.files.get(file)?;
            let rooms: BTreeSet<_> = kinds
                .iter()
                .map(|kind| match kind {
                    AssetKind::Bg | AssetKind::Cg => Some(0),
                    AssetKind::Sprite | AssetKind::Face | AssetKind::Prop => Some(1),
                    AssetKind::Ui => Some(2),
                    _ => None,
                })
                .collect();
            match rooms.into_iter().collect::<Option<Vec<_>>>()?[..] {
                [0] => Some(room),
                [1] => Some(Room::Height(height)),
                [] => None,
                _ => Some(Room::AsIs),
            }
        };
        let pictures: Vec<_> = all
            .iter()
            .filter_map(|(file, _)| Some((file.as_str(), room(file)?)))
            .collect();
        let mut made = shrink(progress, dir, work, &pictures, settings.webp)?;

        for (file, kind) in all {
            let original = dir.join(&file);
            let size = |path: &Path| -> anyhow::Result<u64> {
                let known = fs::metadata(path);
                Ok(known
                    .with_context(|| format!("cannot read `{}`", path.display()))?
                    .len())
            };
            let before = size(&original)?;
            let (source, bytes) = match made.remove(&file) {
                Some((source, format)) => {
                    let name = named_as(&file, format);
                    if name != file {
                        assets.stored.insert(file.clone(), name);
                    }
                    let bytes = size(&source)?;
                    (source, bytes)
                }
                None => (original, before),
            };
            let asset = Asset {
                source,
                kind,
                bytes,
                before,
            };
            assets.files.insert(file, asset);
        }
        // Two pictures of one name in two formats stay two files.
        let clash = |name: &String| assets.files.contains_key(name);
        for (_, name) in assets.stored.iter_mut().filter(|(_, name)| clash(name)) {
            let (stem, format) = name.rsplit_once('.').unwrap_or((name, ""));
            let mut others = (2..).map(|n| format!("{stem}.{n}.{format}"));
            *name = others.find(|name| !clash(name)).unwrap_or_default();
        }
        Ok(assets)
    }

    /// Their paths in the project.
    pub(crate) fn paths(&self) -> impl Iterator<Item = &String> {
        self.files.keys()
    }

    /// What they weigh, kind by kind.
    pub(crate) fn sizes(&self) -> Vec<KindSize> {
        let mut sizes: BTreeMap<_, KindSize> = BTreeMap::new();
        for asset in self.files.values() {
            // What nothing names comes last.
            let kind = (asset.kind.is_none(), asset.kind);
            let size = sizes.entry(kind).or_insert(KindSize {
                kind: asset.kind.map_or("other", AssetKind::as_str),
                files: 0,
                bytes: 0,
                before: 0,
            });
            size.files += 1;
            size.bytes += asset.bytes;
            size.before += asset.before;
        }
        sizes.into_values().collect()
    }

    /// Leaves out those that `wanted` says no to; it hears the path of each in
    /// the project, and where its content is.
    pub(crate) fn keep(
        &mut self,
        wanted: impl Fn(&str, &Path) -> std::io::Result<bool>,
    ) -> anyhow::Result<()> {
        let mut unwanted = Vec::new();
        for (file, asset) in &self.files {
            let wanted = wanted(file, &asset.source);
            if !wanted.with_context(|| format!("cannot read `{file}`"))? {
                unwanted.push(file.clone());
            }
        }
        for file in unwanted {
            self.files.remove(&file);
            self.stored.remove(&file);
        }
        Ok(())
    }

    /// Where the content of each file that goes along is, by its name there.
    fn named(&self) -> BTreeMap<String, PathBuf> {
        let name = |file: &String| self.stored.get(file).unwrap_or(file).clone();
        let files = self.files.iter();
        files
            .map(|(file, asset)| (name(file), asset.source.clone()))
            .collect()
    }

    /// Puts them into the folder `data`, in one file if they are `packed`:
    /// all but videos, which only play from files of their own.
    pub(crate) fn write(&self, data: &Path, packed: bool) -> anyhow::Result<()> {
        let is_video = |name: &str| {
            let format = name.rsplit_once('.').map(|(_, format)| format);
            format.is_some_and(|format| AssetKind::Video.extensions().contains(&format))
        };
        let (archived, loose): (BTreeMap<_, _>, BTreeMap<_, _>) =
            (self.named().into_iter()).partition(|(name, _)| packed && !is_video(name));
        for (name, from) in loose {
            files::copy(&from, &data.join(name))?;
        }
        if !archived.is_empty() {
            let archive = data.join(ARCHIVE);
            fs::create_dir_all(data)
                .and_then(|()| Archive::write(&archive, &archived))
                .with_context(|| format!("cannot write `{}`", archive.display()))?;
        }
        Ok(())
    }
}

fn named_as(file: &str, format: &str) -> String {
    match file.rsplit_once('.') {
        // A `.jpeg` is one still.
        Some((_, "jpeg")) if format == "jpg" => file.to_owned(),
        Some((stem, _)) => format!("{stem}.{format}"),
        None => file.to_owned(),
    }
}

/// Makes the `pictures` that are too large smaller, several at a time; the
/// new file of each, and its format.
fn shrink(
    progress: Progress<'_>,
    dir: &Path,
    work: &Path,
    pictures: &[(&str, Room)],
    webp: bool,
) -> anyhow::Result<BTreeMap<String, (PathBuf, &'static str)>> {
    if pictures.is_empty() {
        return Ok(BTreeMap::new());
    }
    fs::create_dir_all(work)
        .with_context(|| format!("cannot make the folder `{}`", work.display()))?;
    progress(&format!("Looking through {} pictures", pictures.len()));
    let next = AtomicUsize::new(0);
    let one = |at: usize| -> anyhow::Result<Option<(PathBuf, &'static str)>> {
        let (file, room) = pictures[at];
        let path = dir.join(file);
        let bytes = fs::read(&path).with_context(|| format!("cannot read `{}`", path.display()))?;
        let Some((bytes, format)) = pictures::smaller(&bytes, room, webp) else {
            return Ok(None);
        };
        let made = work.join(format!("{at}.{format}"));
        fs::write(&made, bytes).with_context(|| format!("cannot write `{}`", made.display()))?;
        Ok(Some((made, format)))
    };
    let threads = thread::available_parallelism().map_or(2, |count| count.get().min(8));
    let work = || {
        let mut made = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            if at >= pictures.len() {
                return Ok(made);
            }
            if let Some(smaller) = one(at)? {
                made.push((pictures[at].0.to_owned(), smaller));
            }
        }
    };
    let done: Vec<anyhow::Result<Vec<_>>> = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(pictures.len()))
            .map(|_| scope.spawn(work))
            .collect();
        let joined = workers.into_iter().map(|worker| match worker.join() {
            Ok(done) => done,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        joined.collect()
    });
    let mut made = BTreeMap::new();
    for part in done {
        made.extend(part?);
    }
    Ok(made)
}

/// The assets that a game's own code and its scenes write out, for screens
/// that show them by themselves.
struct Named(BTreeSet<String>);

impl Named {
    fn read(project: &Project, dir: &Path) -> anyhow::Result<Self> {
        let mut named = Self(BTreeSet::new());
        for scene in project.scenes() {
            named.take(&scene.source);
        }
        let folder = dir.join("ui");
        if folder.is_dir() {
            for file in files::list(&folder)? {
                let is_text = file.extension().is_some_and(|format| {
                    ["ts", "tsx", "json", "css"]
                        .iter()
                        .any(|text| format == *text)
                });
                if is_text && let Ok(text) = fs::read_to_string(folder.join(file)) {
                    named.take(&text);
                }
            }
        }
        Ok(named)
    }

    fn take(&mut self, text: &str) {
        for (at, _) in text.match_indices(FOLDER) {
            // A name that goes on with something else stands for all it can be.
            let end = |c: char| c.is_control() || "\"'`${}<>()*\\|".contains(c);
            let written = text[at..].split(end).next().unwrap_or_default();
            self.0.insert(written.trim_end().to_owned());
        }
    }

    fn has(&self, file: &str) -> bool {
        self.0.iter().any(|name| file.starts_with(name.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_names_files_and_beginnings_of_them() {
        let mut named = Named(BTreeSet::new());
        named.take("const map = `assets/maps/${town}.png`;\nplay(\"assets/audio/se/a b.ogg\")");
        assert!(named.has("assets/maps/harbor.png"));
        assert!(named.has("assets/audio/se/a b.ogg"));
        assert!(!named.has("assets/audio/se/b.ogg") && !named.has("assets/bg/harbor.png"));
        // Whatever is written like this may be meant.
        named.take("load('assets/' + name)");
        assert!(named.has("assets/bg/harbor.png"));
    }

    #[test]
    fn a_file_keeps_its_name_but_for_the_format() {
        assert_eq!(named_as("assets/bg/a.b.png", "webp"), "assets/bg/a.b.webp");
        assert_eq!(named_as("assets/bg/a.jpeg", "jpg"), "assets/bg/a.jpeg");
    }
}
