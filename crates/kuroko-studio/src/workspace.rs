//! An open game: its files as they are on disk, the edits that are not saved
//! yet, and what both together say.
//!
//! The disk is the source of truth. A file nobody is editing takes over what
//! other programs write to it. One with unsaved edits keeps them, and says
//! that there is another version until its writer picks one; the version that
//! loses is kept in `.cache/recovered`.
//!
//! Edits that are not saved are in `.cache/unsaved` too, for as long as that is
//! so: when the Studio ends without closing the game, they are there again the
//! next time it is opened.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use kuroko_project::{
    CheckReport, DirSource, LoadError, LoadedProject, MANIFEST_FILE, Project, ProjectSource,
    SourceError, read_text,
};
use kuroko_script::Diagnostic;
use kuroko_tools::{
    cache::{self, CACHE},
    check, fault, files, live,
    models::Models,
};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::pictures::{self, Stamp};

/// Why something could not be done with a file.
#[derive(Debug, Error)]
pub enum WorkspaceError {
    /// The folder is not a game, or cannot be read.
    #[error(transparent)]
    Load(#[from] LoadError),
    /// The folder cannot be read.
    #[error(transparent)]
    Source(#[from] SourceError),
    /// The game has no such text file.
    #[error("the game has no file `{0}`")]
    NoSuchFile(String),
    /// A new file would replace one.
    #[error("`{0}` already exists")]
    Exists(String),
    /// Another program changed the file since it was read.
    #[error("`{0}` was changed outside the Studio")]
    Conflict(String),
    /// The path leads out of the game, or is not one the Studio writes.
    #[error("`{0}` is not a file of the game")]
    Outside(String),
    /// The system refused.
    #[error("cannot write `{path}`: {error}")]
    Io {
        /// Project-relative path.
        path: String,
        /// The system's reason.
        error: io::Error,
    },
}

/// Line endings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Encoding {
    crlf: bool,
    mark: bool,
}

impl Encoding {
    /// `text` with `\n` line endings, and how it was written.
    fn read(text: &str) -> (Self, String) {
        let mark = text.starts_with('\u{feff}');
        let text = text.trim_start_matches('\u{feff}');
        let crlf = text
            .find('\n')
            .is_some_and(|newline| text[..newline].ends_with('\r'));
        (Self { crlf, mark }, text.replace("\r\n", "\n"))
    }

    fn write(self, text: &str) -> String {
        let text = match self.crlf {
            true => text.replace('\n', "\r\n"),
            false => text.to_owned(),
        };
        if self.mark {
            format!("\u{feff}{text}")
        } else {
            text
        }
    }
}

/// A text file of the game.
#[derive(Debug, Clone, Default)]
struct TextFile {
    encoding: Encoding,
    /// What the disk had when it was last read or written.
    disk: String,
    /// What it should become.
    draft: Option<String>,
    /// What another program wrote meanwhile; `None` in it is a deletion.
    other: Option<Option<String>>,
    /// Which text of another program it was taken from.
    version: u32,
}

impl TextFile {
    fn text(&self) -> &str {
        self.draft.as_deref().unwrap_or(&self.disk)
    }
}

/// The folder in the cache for edits that are not saved. Each Studio has its
/// own in it, as two may have the same game open.
const UNSAVED: &str = "unsaved";

/// An edit that is not saved, as the cache has it.
#[derive(Serialize, Deserialize)]
struct Unsaved {
    file: String,
    /// The text it was made on top of.
    base: String,
    text: String,
}

/// The files that are not read here, and what tells two versions of one apart.
type Others = BTreeMap<String, Option<Stamp>>;

type Unread = BTreeMap<String, SourceError>;

/// What happened on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Changes {
    /// The files that are different now; new ones that are not text are not
    /// among them.
    pub files: Vec<String>,
    /// The ones with unsaved edits and another version on disk.
    pub conflicts: Vec<String>,
    /// Whether files came or went.
    pub listing: bool,
}

impl Changes {
    /// Whether nothing happened.
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.conflicts.is_empty() && !self.listing
    }
}

/// Which version of a file its writer keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// The one with the unsaved edits.
    Mine,
    /// The one on disk.
    Disk,
}

/// An open game.
pub struct Workspace {
    root: PathBuf,
    texts: BTreeMap<String, TextFile>,
    /// The text files that cannot be read, and why. One of them can have unsaved
    /// edits from before.
    unread: Unread,
    /// Everything that is not text, or not the game's to read.
    others: Others,
    /// Where the current version of a picture is, when it was replaced.
    copies: BTreeMap<String, String>,
    /// How many texts of other programs were taken in since the game was opened.
    taken: u32,
    /// The files with unsaved edits that are in the cache.
    kept: BTreeSet<String>,
    /// The files with edits of a Studio that did not close the game.
    restored: Vec<String>,
    loaded: LoadedProject,
    report: CheckReport,
    /// What is in the models of its characters.
    models: Models,
    /// Why the files as they are now are no game; the fields above are then
    /// from before.
    broken: Option<Broken>,
}

/// Why the game cannot be read as it is now.
#[derive(Debug, Clone)]
pub struct Broken {
    /// What is wrong, in one sentence.
    pub message: String,
    /// Where, when it is one place.
    pub diagnostic: Option<Diagnostic>,
}

impl From<LoadError> for Broken {
    fn from(error: LoadError) -> Self {
        let message = error.to_string();
        let diagnostic = match error {
            LoadError::Manifest(diagnostic) => Some(*diagnostic),
            _ => None,
        };
        Self {
            message,
            diagnostic,
        }
    }
}

/// Whether the Studio keeps the content of the file `path`.
pub(crate) fn is_text(path: &str) -> bool {
    const FOLDERS: [(&str, &str); 10] = [
        ("characters/", ".yaml"),
        ("animations/", ".yaml"),
        ("world/", ".md"),
        ("glossary/", ".md"),
        ("locales/", ".json"),
        ("scenes/", ".scene.md"),
        ("assets/props/", ".yaml"),
        ("assets/particles/", ".yaml"),
        ("assets/effects/", ".wgsl"),
        ("assets/transitions/", ".wgsl"),
    ];
    let known = [
        MANIFEST_FILE,
        "theme.json",
        "directives.yaml",
        "ui/extensions.json",
    ];
    known.contains(&path)
        || (FOLDERS.iter()).any(|(folder, end)| path.starts_with(folder) && path.ends_with(end))
}

impl Workspace {
    /// Opens the game in `root`.
    pub fn open(root: &Path) -> Result<Self, WorkspaceError> {
        let source = DirSource::new(root)?;
        let mut texts = BTreeMap::new();
        let mut unread = Unread::new();
        let mut others = Others::new();
        for path in source.files() {
            if is_text(&path) {
                match source.read_text(&path) {
                    Ok(text) => {
                        let (encoding, disk) = Encoding::read(&text);
                        let file = TextFile {
                            encoding,
                            disk,
                            ..TextFile::default()
                        };
                        texts.insert(path, file);
                    }
                    Err(error) => _ = unread.insert(path, error),
                }
            } else {
                let stamp = pictures::stamp(&root.join(&path));
                others.insert(path, stamp);
            }
        }
        let left = left_unsaved(root, &mut texts);
        let files = Files {
            texts: &texts,
            unread: &unread,
            others: &others,
        };
        // Edits must not keep the game from being opened.
        let (loaded, broken) = match Project::load(&files) {
            Ok(loaded) => (loaded, None),
            Err(error) if left.is_empty() => return Err(error.into()),
            Err(error) => (Project::load(&source)?, Some(error.into())),
        };
        let mut models = Models::with_readers(root, kuroko_stage_gpu::readers());
        let report = check(&loaded, &mut models);
        pictures::clear(&root.join(CACHE));
        let mut workspace = Self {
            root: root.to_owned(),
            texts,
            unread,
            others,
            copies: BTreeMap::new(),
            taken: 0,
            kept: BTreeSet::new(),
            restored: Vec::new(),
            loaded,
            report,
            models,
            broken,
        };
        workspace.copy_replaced();
        for (file, was) in left {
            workspace.keep(&file);
            // It goes once this Studio has it, or when there is nothing in it.
            let entry = workspace.texts.get(&file);
            let edited = entry.is_some_and(|entry| entry.draft.is_some());
            let moved = workspace.unsaved_file(&file).is_ok_and(|now| now != was);
            if !edited || (moved && workspace.kept.contains(&file)) {
                let _ = fs::remove_file(&was);
                let _ = was.parent().map(fs::remove_dir);
            }
            if edited && !workspace.restored.contains(&file) {
                workspace.restored.push(file);
            }
        }
        Ok(workspace)
    }

    /// What is in the models of its characters.
    pub fn models(&self) -> &Models {
        &self.models
    }

    /// The files with edits that were not saved when the Studio ended the last
    /// time, without closing the game. They are unsaved edits again.
    pub fn restored(&self) -> &[String] {
        &self.restored
    }

    /// Lets go of the game. Edits that are still not saved are given up; they
    /// stay in `.cache/recovered`.
    pub fn close(&mut self) {
        let unsaved: Vec<String> = self.unsaved().map(str::to_owned).collect();
        for file in unsaved {
            let text = self.text(&file).unwrap_or_default().to_owned();
            // What cannot be put there comes back the next time.
            if self.recover(&file, &text).is_ok() {
                self.forget(&file);
            }
        }
    }

    /// Where the cache has the unsaved edits of a file.
    fn unsaved_file(&self, file: &str) -> Result<PathBuf, io::ErrorKind> {
        let folder = self.cache().map_err(|error| error.kind())?;
        let folder = folder.join(UNSAVED).join(std::process::id().to_string());
        let name = file.replace('%', "%25").replace('/', "%2F");
        Ok(folder.join(format!("{name}.json")))
    }

    /// Has the unsaved edits of a file in the cache, or not when there are none.
    /// That is for the worst case: where it cannot be done, the work goes on.
    fn keep(&mut self, file: &str) {
        let Some((entry, text)) = self
            .texts
            .get(file)
            .and_then(|entry| Some((entry, entry.draft.as_ref()?)))
        else {
            return self.forget(file);
        };
        let unsaved = Unsaved {
            file: file.to_owned(),
            base: entry.disk.clone(),
            text: text.clone(),
        };
        let kept = self.unsaved_file(file).is_ok_and(|kept| {
            let unsaved = serde_json::to_string(&unsaved).unwrap_or_default();
            files::write(&kept, unsaved).is_ok()
        });
        if kept {
            self.kept.insert(file.to_owned());
        }
    }

    fn forget(&mut self, file: &str) {
        if self.kept.remove(file)
            && let Ok(kept) = self.unsaved_file(file)
        {
            let _ = fs::remove_file(&kept);
            // The folder goes with the last of them.
            let _ = kept.parent().map(fs::remove_dir);
        }
    }

    /// The game's folder.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The game as the unsaved edits have it.
    pub fn project(&self) -> &Project {
        &self.loaded.project
    }

    /// What is wrong with it.
    pub fn report(&self) -> &CheckReport {
        &self.report
    }

    /// Why the files as they are now are no game, if they are not.
    pub fn broken(&self) -> Option<&Broken> {
        self.broken.as_ref()
    }

    /// The game's files, unsaved edits included.
    pub fn source(&self) -> impl ProjectSource + '_ {
        Files {
            texts: &self.texts,
            unread: &self.unread,
            others: &self.others,
        }
    }

    /// The text of a file, with `\n` line endings.
    pub fn text(&self, file: &str) -> Option<&str> {
        self.texts.get(file).map(TextFile::text)
    }

    /// The names of the text files.
    pub fn text_files(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(String::as_str)
    }

    /// Whether the game has this file.
    pub fn has(&self, file: &str) -> bool {
        self.texts.contains_key(file)
            || self.unread.contains_key(file)
            || self.others.contains_key(file)
    }

    /// The files with unsaved edits.
    pub fn unsaved(&self) -> impl Iterator<Item = &str> {
        let drafts = self.texts.iter().filter(|(_, file)| file.draft.is_some());
        drafts.map(|(path, _)| path.as_str())
    }

    /// The files with unsaved edits and another version on disk.
    pub fn conflicts(&self) -> impl Iterator<Item = &str> {
        let others = self.texts.iter().filter(|(_, file)| file.other.is_some());
        others.map(|(path, _)| path.as_str())
    }

    /// Where the pictures that were replaced are to be read from, as paths in
    /// the game's folder.
    pub fn copies(&self) -> &BTreeMap<String, String> {
        &self.copies
    }

    /// Copies the pictures that were replaced and have no copy yet.
    fn copy_replaced(&mut self) {
        for (file, stamp) in &self.others {
            let Some(stamp) = *stamp else { continue };
            if self.copies.contains_key(file) || !pictures::was_replaced(&self.root.join(file)) {
                continue;
            }
            // One that is still being written comes with its next change.
            let copy = self
                .cache()
                .and_then(|cache| pictures::copy(&self.root, &cache, file, stamp));
            if let Ok(copy) = copy
                && let Ok(copy) = copy.strip_prefix(&self.root)
            {
                let copy = copy.to_string_lossy().replace('\\', "/");
                self.copies.insert(file.clone(), copy);
            }
        }
    }

    /// Where a file is, if its path stays inside the game.
    pub fn path(&self, file: &str) -> Result<PathBuf, WorkspaceError> {
        files::inside(&self.root, file).ok_or_else(|| WorkspaceError::Outside(file.to_owned()))
    }

    /// Which text of another program a file was taken from: what is written on
    /// top of it is given to `edit_from` with it.
    pub fn version(&self, file: &str) -> Option<u32> {
        self.texts.get(file).map(|entry| entry.version)
    }

    /// Changes a file as `edit` does, for an editor that had the text of
    /// `version`. When another program's text was taken in since, the editor
    /// did not know of it, and the file becomes a conflict.
    pub fn edit_from(
        &mut self,
        file: &str,
        version: u32,
        text: &str,
    ) -> Result<bool, WorkspaceError> {
        let entry = self.entry(file)?;
        let missed = entry.version != version && entry.other.is_none();
        if missed && entry.text() != text.replace("\r\n", "\n") {
            entry.other = Some(Some(entry.disk.clone()));
        }
        self.edit(file, text)
    }

    /// Changes a file without saving it. Whether anything changed.
    pub fn edit(&mut self, file: &str, text: &str) -> Result<bool, WorkspaceError> {
        let entry = self.entry(file)?;
        let text = text.replace("\r\n", "\n");
        if entry.text() == text {
            return Ok(false);
        }
        entry.draft = (text != entry.disk || entry.other.is_some()).then_some(text);
        self.keep(file);
        self.reload();
        Ok(true)
    }

    /// Writes a file's unsaved edits. A file that another program changed
    /// meanwhile is left as it is, and becomes a conflict.
    pub fn save(&mut self, file: &str) -> Result<(), WorkspaceError> {
        let path = self.path(file)?;
        let entry = self.entry(file)?;
        let Some(draft) = &entry.draft else {
            return Ok(());
        };
        if entry.other.is_some() {
            return Err(WorkspaceError::Conflict(file.to_owned()));
        }
        let now = match read(&path, file) {
            Ok((_, text)) => Some(text),
            Err(SourceError::NotFound(_) | SourceError::NotText { .. }) => None,
            // Another program is at it, as it seems.
            Err(error) => return Err(error.into()),
        };
        // A file that is not there any more, or no text, is written again only on
        // purpose.
        if now.as_ref() != Some(&entry.disk) && now.as_ref() != Some(draft) {
            entry.other = Some(now);
            return Err(WorkspaceError::Conflict(file.to_owned()));
        }
        write(&path, file, &entry.encoding.write(draft))?;
        entry.disk = entry.draft.take().unwrap_or_default();
        self.forget(file);
        Ok(())
    }

    /// Changes a file and saves it, for edits that are done as they are made.
    pub fn put(&mut self, file: &str, text: &str) -> Result<(), WorkspaceError> {
        self.edit(file, text)?;
        self.save(file)
    }

    /// Adds a text file.
    pub fn create(&mut self, file: &str, text: &str) -> Result<(), WorkspaceError> {
        let path = self.path(file)?;
        if !is_text(file) {
            return Err(WorkspaceError::Outside(file.to_owned()));
        }
        // A disk that ignores case has one file for two names.
        if self.has(file) || path.exists() {
            return Err(WorkspaceError::Exists(file.to_owned()));
        }
        write(&path, file, text)?;
        let entry = TextFile {
            disk: text.to_owned(),
            ..TextFile::default()
        };
        self.texts.insert(file.to_owned(), entry);
        self.reload();
        Ok(())
    }

    /// Takes a text file out of the game; it stays in `.cache/recovered`.
    pub fn remove(&mut self, file: &str) -> Result<(), WorkspaceError> {
        let path = self.path(file)?;
        let text = self.entry(file)?.text().to_owned();
        self.recover(file, &text)?;
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                let path = file.to_owned();
                return Err(WorkspaceError::Io { path, error });
            }
            _ => {}
        }
        self.texts.remove(file);
        self.forget(file);
        self.reload();
        Ok(())
    }

    /// Settles a conflict.
    pub fn resolve(&mut self, file: &str, keep: Keep) -> Result<(), WorkspaceError> {
        let entry = self.entry(file)?;
        let Some(other) = entry.other.clone() else {
            return Ok(());
        };
        let loses = match keep {
            Keep::Mine => other.clone(),
            Keep::Disk => Some(entry.text().to_owned()),
        };
        if let Some(text) = loses {
            self.recover(file, &text)?;
        }
        let path = self.path(file)?;
        // What is no text loses as it is.
        self.unread.remove(file);
        if other.is_none()
            && let Err(error @ SourceError::NotText { .. }) = read(&path, file)
        {
            match keep {
                Keep::Mine => self.recover_from(file, &path)?,
                Keep::Disk => _ = self.unread.insert(file.to_owned(), error),
            }
        }
        let entry = self.entry(file)?;
        match (keep, other) {
            (Keep::Mine, _) => {
                let mine = entry.text().to_owned();
                // It stays a conflict when it cannot be written.
                write(&path, file, &entry.encoding.write(&mine))?;
                entry.disk = mine;
                entry.draft = None;
                entry.other = None;
            }
            (Keep::Disk, Some(other)) => {
                entry.disk = other;
                entry.draft = None;
                entry.other = None;
            }
            (Keep::Disk, None) => {
                self.texts.remove(file);
            }
        }
        self.forget(file);
        self.reload();
        Ok(())
    }

    /// Reads the disk again after other programs wrote to it.
    pub fn sync(&mut self) -> Result<Changes, WorkspaceError> {
        let source = DirSource::new(&self.root)?;
        let mut changes = Changes::default();
        let mut others = Others::new();
        let mut unread = Unread::new();
        let mut seen = BTreeSet::new();
        for path in source.files() {
            if !is_text(&path) {
                let stamp = pictures::stamp(&self.root.join(&path));
                others.insert(path, stamp);
                continue;
            }
            seen.insert(path.clone());
            let (encoding, text) = match read(&self.root.join(&path), &path) {
                Ok(read) => read,
                Err(error) => {
                    let not_text = matches!(error, SourceError::NotText { .. });
                    match self.texts.get_mut(&path) {
                        // Another program is at it: it comes with its next change.
                        Some(_) if !not_text => continue,
                        Some(entry) if entry.draft.is_some() => {
                            if entry.other != Some(None) {
                                entry.other = Some(None);
                                changes.conflicts.push(path.clone());
                            }
                        }
                        Some(_) => {
                            self.texts.remove(&path);
                            changes.files.push(path.clone());
                        }
                        None => {}
                    }
                    unread.insert(path, error);
                    continue;
                }
            };
            let Some(entry) = self.texts.get_mut(&path) else {
                self.taken += 1;
                let entry = TextFile {
                    encoding,
                    disk: text,
                    version: self.taken,
                    ..TextFile::default()
                };
                self.texts.insert(path.clone(), entry);
                changes.files.push(path);
                changes.listing = true;
                continue;
            };
            let known = match &entry.other {
                Some(other) => other.as_deref() == Some(&text),
                None => entry.disk == text,
            };
            if known {
                continue;
            }
            match &entry.draft {
                Some(draft) if *draft != text => {
                    entry.other = Some(Some(text));
                    changes.conflicts.push(path);
                }
                draft => {
                    // The same edit made twice is no news to the editors.
                    if draft.is_none() {
                        self.taken += 1;
                        entry.version = self.taken;
                        changes.files.push(path);
                    }
                    entry.encoding = encoding;
                    entry.disk = text;
                    entry.draft = None;
                    entry.other = None;
                }
            }
        }
        let settled = |file: &&String| {
            self.texts
                .get(*file)
                .is_none_or(|file| file.draft.is_none())
        };
        let settled: Vec<String> = self.kept.iter().filter(settled).cloned().collect();
        for file in settled {
            self.forget(&file);
        }
        let gone: Vec<String> = self
            .texts
            .keys()
            .filter(|path| !seen.contains(*path))
            .cloned()
            .collect();
        for path in gone {
            let entry = self.entry(&path)?;
            if entry.draft.is_some() {
                if entry.other != Some(None) {
                    entry.other = Some(None);
                    changes.conflicts.push(path);
                }
                continue;
            }
            self.texts.remove(&path);
            changes.files.push(path);
            changes.listing = true;
        }
        changes.listing |= self.unread != unread;
        self.unread = unread;
        changes.listing |= !self.others.keys().eq(others.keys());
        for (path, before) in &self.others {
            let now = others.get(path);
            if now == Some(before) {
                continue;
            }
            pictures::replaced(&self.root.join(path));
            self.copies.remove(path);
            if now.is_some() {
                changes.files.push(path.clone());
            }
        }
        self.others = others;
        self.copy_replaced();
        if !changes.is_empty() {
            self.reload();
        }
        Ok(changes)
    }

    /// The folder for the Studio's own files, which no version control sees.
    pub fn cache(&self) -> io::Result<PathBuf> {
        cache::folder(&self.root)
    }

    /// Keeps a version of a file that is about to be lost.
    fn recover(&self, file: &str, text: &str) -> Result<(), WorkspaceError> {
        let kept = cache::recovered(&self.root, file);
        let kept = kept.and_then(|kept| files::replace(&kept, text.as_bytes()));
        kept.map_err(|error| WorkspaceError::Io {
            path: file.to_owned(),
            error,
        })
    }

    /// Keeps a file that is about to be lost as it is on disk.
    fn recover_from(&self, file: &str, path: &Path) -> Result<(), WorkspaceError> {
        let kept = cache::recovered(&self.root, file);
        let kept = kept.and_then(|kept| fs::copy(path, kept));
        kept.map(|_| ()).map_err(|error| WorkspaceError::Io {
            path: file.to_owned(),
            error,
        })
    }

    fn entry(&mut self, file: &str) -> Result<&mut TextFile, WorkspaceError> {
        let entry = self.texts.get_mut(file);
        entry.ok_or_else(|| WorkspaceError::NoSuchFile(file.to_owned()))
    }

    fn reload(&mut self) {
        let files = Files {
            texts: &self.texts,
            unread: &self.unread,
            others: &self.others,
        };
        let models = &mut self.models;
        let read = fault::caught(|| {
            Project::load(&files).map(|loaded| {
                let report = check(&loaded, models);
                (loaded, report)
            })
        });
        self.take(read);
    }

    fn take(&mut self, read: Result<Result<(LoadedProject, CheckReport), LoadError>, String>) {
        // Unless it could be read, the last game that could stays on screen.
        match read {
            Ok(Ok((loaded, report))) => {
                self.report = report;
                self.loaded = loaded;
                self.broken = None;
            }
            Ok(Err(error)) => self.broken = Some(error.into()),
            // The edits are fine, and can be saved.
            Err(said) => {
                self.broken = Some(Broken {
                    message: format!("reading them met a fault of Kuroko itself ({said})"),
                    diagnostic: None,
                });
            }
        }
    }
}

/// Puts the edits into `texts` that a Studio left when it ended without closing
/// the game at `root`: the files, and where the cache has the edits.
fn left_unsaved(root: &Path, texts: &mut BTreeMap<String, TextFile>) -> Vec<(String, PathBuf)> {
    let list = |folder: &Path| {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        entries.map(|entry| entry.path()).collect::<Vec<_>>()
    };
    let folders = list(&root.join(CACHE).join(UNSAVED));
    // They may be those of another window, which is still at work.
    if folders.is_empty() || live::find(root).is_some() {
        return Vec::new();
    }
    let mut found: Vec<_> = folders.iter().flat_map(|folder| list(folder)).collect();
    // The latest edit of a file is the one that stays.
    found.sort_by_key(|kept| fs::metadata(kept).and_then(|kept| kept.modified()).ok());
    let mut left = Vec::new();
    for kept in found {
        let read = fs::read(&kept).ok();
        let read = read.and_then(|text| serde_json::from_slice::<Unsaved>(&text).ok());
        let Some(Unsaved { file, base, text }) = read else {
            continue;
        };
        if !is_text(&file) || files::inside(root, &file).is_none() {
            continue;
        }
        // An earlier edit may have come before this one.
        let on_disk = |entry: &TextFile| entry.other != Some(None);
        let there = texts.get(&file).is_some_and(on_disk);
        let entry = texts.entry(file.clone()).or_default();
        entry.other = match there {
            // The file may have changed since.
            true => (entry.disk != base).then(|| Some(entry.disk.clone())),
            false => Some(None),
        };
        entry.draft = Some(text);
        if there && entry.draft.as_ref() == Some(&entry.disk) {
            entry.draft = None;
            entry.other = None;
        }
        left.push((file, kept));
    }
    left
}

fn read(path: &Path, file: &str) -> Result<(Encoding, String), SourceError> {
    read_text(path, file).map(|text| Encoding::read(&text))
}

fn write(path: &Path, file: &str, text: &str) -> Result<(), WorkspaceError> {
    let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
    folder
        .and_then(|()| files::replace(path, text.as_bytes()))
        .map_err(|error| WorkspaceError::Io {
            path: file.to_owned(),
            error,
        })
}

/// The files of a workspace as the core crates read them.
struct Files<'a> {
    texts: &'a BTreeMap<String, TextFile>,
    unread: &'a Unread,
    others: &'a Others,
}

impl ProjectSource for Files<'_> {
    fn files(&self) -> Vec<String> {
        let mut files: Vec<_> = self
            .texts
            .keys()
            .chain(self.unread.keys())
            .chain(self.others.keys())
            .cloned()
            .collect();
        files.sort();
        files.dedup();
        files
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        if let Some(file) = self.texts.get(path) {
            return Ok(file.text().to_owned());
        }
        let why = self.unread.get(path).cloned();
        Err(why.unwrap_or_else(|| SourceError::NotFound(path.to_owned())))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use kuroko_project::ProjectBundle;

    use super::*;

    const SCENE: &str = "scenes/a.scene.md";
    const MANIFEST: &str =
        r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#;

    /// A folder for one test, taken away at its end.
    pub(crate) struct Folder(pub(crate) PathBuf);

    impl Folder {
        pub(crate) fn new(name: &str) -> Self {
            let name = format!("kuroko-studio-{name}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).expect("a folder");
            Self(folder)
        }

        pub(crate) fn write(&self, file: &str, text: &str) {
            write(&self.0.join(file), file, text).expect("written");
        }

        pub(crate) fn read(&self, file: &str) -> String {
            fs::read_to_string(self.0.join(file)).expect("a file")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn game(name: &str) -> (Folder, Workspace) {
        let folder = Folder::new(name);
        folder.write(MANIFEST_FILE, MANIFEST);
        folder.write(SCENE, "## start\r\n\r\nOne.\r\n\r\n@ending x\r\n");
        let workspace = Workspace::open(&folder.0).expect("a game");
        (folder, workspace)
    }

    #[test]
    fn edits_are_seen_at_once_and_saved_as_they_were_written() {
        let (folder, mut game) = game("save");
        let text = game.text(SCENE).expect("a scene").replace("One", "Two");
        assert!(!text.contains('\r'));
        assert!(game.edit(SCENE, &text).expect("edited"));
        assert!(!game.edit(SCENE, &text).expect("the same"));
        let scene = game.project().scene("a").expect("a scene");
        assert!(scene.source.contains("Two."));
        assert_eq!(game.unsaved().collect::<Vec<_>>(), [SCENE]);
        assert!(folder.read(SCENE).contains("One."));
        game.save(SCENE).expect("saved");
        assert_eq!(
            folder.read(SCENE),
            "## start\r\n\r\nTwo.\r\n\r\n@ending x\r\n"
        );
        assert_eq!(game.unsaved().count(), 0);
        assert!(
            game.sync().expect("read").is_empty(),
            "its own save is no news"
        );
    }

    #[test]
    fn files_nobody_edits_follow_the_disk() {
        let (folder, mut game) = game("follow");
        folder.write(SCENE, "## start\n\nThree.\n");
        folder.write("world/town.md", "# Town\n");
        folder.write("assets/bg/x.png", "");
        let changes = game.sync().expect("read");
        assert_eq!(changes.files, [SCENE, "world/town.md"]);
        assert!(changes.listing && changes.conflicts.is_empty());
        assert_eq!(game.text(SCENE), Some("## start\n\nThree.\n"));
        fs::remove_file(folder.0.join("world/town.md")).expect("gone");
        assert_eq!(game.sync().expect("read").files, ["world/town.md"]);
    }

    #[test]
    fn translations_are_read_and_checked_with_the_game() {
        let (folder, mut game) = game("translated");
        folder.write("locales/ja.json", "{");
        assert_eq!(game.sync().expect("read").files, ["locales/ja.json"]);
        assert!(
            game.report()
                .diagnostics
                .iter()
                .any(|found| found.file == "locales/ja.json"),
            "a damaged file is reported"
        );
        let words = r#"{ "schema_version": 1, "language": "ja", "beats": {} }"#;
        folder.write("locales/ja.json", words);
        assert_eq!(game.sync().expect("read").files, ["locales/ja.json"]);
        assert!(game.project().translation("ja").is_some());
    }

    #[test]
    fn unsaved_edits_survive_another_program() {
        for keep in [Keep::Mine, Keep::Disk] {
            let (folder, mut game) = game(&format!("conflict-{keep:?}"));
            game.edit(SCENE, "## start\n\nMine.\n").expect("edited");
            folder.write(SCENE, "## start\n\nTheirs.\n");
            // Saving looks at the disk itself: the watcher may be late.
            assert!(matches!(game.save(SCENE), Err(WorkspaceError::Conflict(_))));
            assert!(game.sync().expect("read").is_empty(), "it is known already");
            assert_eq!(game.conflicts().collect::<Vec<_>>(), [SCENE]);
            assert!(folder.read(SCENE).contains("Theirs."));
            game.resolve(SCENE, keep).expect("settled");
            let (kept, lost) = match keep {
                Keep::Mine => ("Mine.", "Theirs."),
                Keep::Disk => ("Theirs.", "Mine."),
            };
            assert!(game.text(SCENE).is_some_and(|text| text.contains(kept)));
            assert!(folder.read(SCENE).contains(kept));
            assert_eq!((game.unsaved().count(), game.conflicts().count()), (0, 0));
            let recovered = fs::read_dir(folder.0.join(".cache/recovered")).expect("a folder");
            let recovered = recovered.last().expect("a file").expect("a file");
            let recovered = fs::read_to_string(recovered.path()).expect("text");
            assert!(recovered.contains(lost));
        }
    }

    #[test]
    fn an_edit_of_a_text_that_was_replaced_is_a_conflict() {
        let (folder, mut game) = game("late");
        let before = game.version(SCENE).expect("a file");
        folder.write(SCENE, "## start\n\nTheirs.\n");
        assert_eq!(game.sync().expect("read").files, [SCENE]);
        // It was being written while the disk was read.
        let mine = "## start\n\nMine.\n";
        assert!(game.edit_from(SCENE, before, mine).expect("edited"));
        assert_eq!(game.conflicts().collect::<Vec<_>>(), [SCENE]);
        assert!(matches!(game.save(SCENE), Err(WorkspaceError::Conflict(_))));
        assert!(folder.read(SCENE).contains("Theirs."));
        game.resolve(SCENE, Keep::Mine).expect("settled");
        assert!(folder.read(SCENE).contains("Mine."));

        let now = game.version(SCENE).expect("a file");
        assert_ne!(before, now);
        let more = "## start\n\nMine, still.\n";
        assert!(game.edit_from(SCENE, now, more).expect("edited"));
        assert_eq!(game.conflicts().count(), 0);
        game.save(SCENE).expect("saved");
        // What came to the same is none.
        assert!(!game.edit_from(SCENE, before, more).expect("the same"));
        assert_eq!(game.conflicts().count(), 0);
    }

    #[test]
    fn a_broken_manifest_leaves_the_last_game() {
        let (_folder, mut game) = game("broken");
        game.edit(MANIFEST_FILE, "{").expect("edited");
        let broken = game.broken().expect("broken");
        assert!(broken.diagnostic.is_some());
        assert_eq!(game.project().manifest.title, "T");
        game.edit(MANIFEST_FILE, MANIFEST).expect("edited");
        assert!(game.broken().is_none());
        assert_eq!(game.unsaved().count(), 0, "it is as on disk");
    }

    #[test]
    fn a_fault_in_reading_the_game_costs_no_edit() {
        let (folder, mut game) = game("fault");
        let text = game.text(SCENE).expect("a scene").replace("One", "Two");
        assert!(game.edit(SCENE, &text).expect("edited"));
        game.take(fault::caught(|| panic!("no luck")));
        let broken = game.broken().expect("broken");
        assert!(broken.message.contains("no luck"));
        assert_eq!(game.project().manifest.title, "T");
        assert_eq!(game.unsaved().collect::<Vec<_>>(), [SCENE]);
        game.save(SCENE).expect("saved");
        assert!(folder.read(SCENE).contains("Two."));
        assert!(game.edit(SCENE, &format!("{text}\n")).expect("edited"));
        assert!(game.broken().is_none(), "it can be read again");
    }

    #[test]
    fn a_comment_that_is_being_written_is_kept() {
        let (folder, mut game) = game("comment");
        let text = game.text(SCENE).expect("a scene").to_owned();
        for comment in ["<!--", "<!-->", "<!--->", "<!---->"] {
            let text = text.replace("One.", &format!("One.\n\n{comment}"));
            assert!(game.edit(SCENE, &text).expect("edited"), "{comment}");
            assert!(game.broken().is_none(), "{comment}");
            game.save(SCENE).expect("saved");
            assert!(folder.read(SCENE).contains(comment));
        }
    }

    fn unsaved(folder: &Folder) -> usize {
        let folders = fs::read_dir(folder.0.join(".cache").join(UNSAVED));
        let folders = folders.into_iter().flatten().flatten();
        folders
            .map(|folder| fs::read_dir(folder.path()).expect("a folder").count())
            .sum()
    }

    #[test]
    fn edits_outlive_a_studio_that_ended_too_soon() {
        let (folder, mut game) = game("ended");
        let text = game.text(SCENE).expect("a scene").replace("One", "Two");
        game.create("world/a.md", "# A\n").expect("created");
        game.edit(SCENE, "never mind").expect("edited");
        game.edit(SCENE, &text).expect("edited");
        game.edit("world/a.md", "# B\n").expect("edited");
        // It is not dropped as in a crash, but nothing is done then either.
        drop(game);

        let mut game = Workspace::open(&folder.0).expect("a game");
        assert_eq!(game.restored(), [SCENE, "world/a.md"]);
        assert_eq!(game.text(SCENE), Some(&*text));
        assert_eq!(game.conflicts().count(), 0);
        assert!(folder.read(SCENE).contains("One."), "it is not saved yet");
        assert_eq!(game.project().lore[0].title, "B");
        game.save(SCENE).expect("saved");
        assert!(folder.read(SCENE).contains("Two."));
        assert_eq!(unsaved(&folder), 1);
        // An edit that is taken back is none.
        game.edit("world/a.md", "# A\n").expect("edited");
        assert_eq!(unsaved(&folder), 0);
        drop(game);
        let game = Workspace::open(&folder.0).expect("a game");
        assert!(game.restored().is_empty() && game.unsaved().next().is_none());
    }

    #[test]
    fn edits_that_come_back_do_not_undo_the_work_of_others() {
        let (folder, mut game) = game("ended-conflict");
        game.create("world/a.md", "# A\n").expect("created");
        game.create("world/b.md", "# A\n").expect("created");
        for file in [SCENE, "world/a.md", "world/b.md"] {
            game.edit(file, "# Mine\n").expect("edited");
        }
        drop(game);
        folder.write(SCENE, "# Theirs\n");
        folder.write("world/b.md", "# Mine\n");
        fs::remove_file(folder.0.join("world/a.md")).expect("removed");

        let mut game = Workspace::open(&folder.0).expect("a game");
        assert_eq!(game.restored(), [SCENE, "world/a.md"], "the third is saved");
        assert_eq!(game.conflicts().collect::<Vec<_>>(), [SCENE, "world/a.md"]);
        assert!(game.save(SCENE).is_err());
        game.resolve(SCENE, Keep::Disk).expect("settled");
        game.resolve("world/a.md", Keep::Mine).expect("settled");
        assert_eq!(folder.read(SCENE), "# Theirs\n");
        assert_eq!(folder.read("world/a.md"), "# Mine\n");
        assert_eq!(unsaved(&folder), 0);
    }

    #[test]
    fn the_latest_of_several_edits_comes_back() {
        let (folder, game) = game("several");
        drop(game);
        let disk = folder.read(SCENE).replace("\r\n", "\n");
        let leave = |studio: u32, file: &str, base: &str, text: &str| {
            let left = serde_json::json!({ "file": file, "base": base, "text": text });
            folder.write(
                &format!(".cache/unsaved/{studio}/x.json"),
                &left.to_string(),
            );
            // Two files may have to be told apart by their times.
            std::thread::sleep(std::time::Duration::from_millis(30));
        };
        // The latest one got to the disk, so the one before it is history.
        leave(1, SCENE, "Before.\n", "Older.\n");
        leave(2, SCENE, "Before.\n", &disk);
        let game = Workspace::open(&folder.0).expect("a game");
        assert!(game.restored().is_empty());
        assert_eq!(game.text(SCENE), Some(&*disk));
        assert_eq!((game.conflicts().count(), unsaved(&folder)), (0, 0));
        drop(game);
        // A file that is gone stays gone, whichever edit is looked at.
        leave(1, "world/a.md", "A\n", "Older.\n");
        leave(2, "world/a.md", "A\n", "Newer.\n");
        let mut game = Workspace::open(&folder.0).expect("a game");
        assert_eq!(game.restored(), ["world/a.md"]);
        assert_eq!(game.text("world/a.md"), Some("Newer.\n"));
        game.resolve("world/a.md", Keep::Disk).expect("settled");
        assert!(!folder.0.join("world/a.md").exists() && !game.has("world/a.md"));
        assert_eq!(unsaved(&folder), 0);
    }

    #[test]
    fn edits_that_broke_the_game_come_back_too() {
        let (folder, mut game) = game("ended-broken");
        game.edit(MANIFEST_FILE, "{").expect("edited");
        drop(game);
        let mut game = Workspace::open(&folder.0).expect("a game");
        assert!(game.broken().is_some());
        assert_eq!(game.project().manifest.title, "T");
        assert_eq!(game.text(MANIFEST_FILE), Some("{"));
        game.edit(MANIFEST_FILE, MANIFEST).expect("edited");
        assert!(game.broken().is_none());
        assert_eq!(unsaved(&folder), 0);
    }

    #[test]
    fn edits_that_are_given_up_stay_in_the_cache() {
        let (folder, mut game) = game("given-up");
        game.edit(SCENE, "Mine.\n").expect("edited");
        folder.write(SCENE, "Theirs.\n");
        assert!(game.save(SCENE).is_err());
        game.close();
        assert_eq!(unsaved(&folder), 0);
        let recovered = fs::read_dir(folder.0.join(".cache/recovered")).expect("a folder");
        let recovered = recovered.map(|entry| entry.expect("a file").path()).next();
        let recovered = fs::read_to_string(recovered.expect("a file")).expect("text");
        assert_eq!(recovered, "Mine.\n");
        let game = Workspace::open(&folder.0).expect("a game");
        assert!(game.restored().is_empty());
    }

    #[test]
    fn edits_of_another_window_are_left_to_it() {
        let (folder, mut game) = game("two");
        game.edit(SCENE, "Mine.\n").expect("edited");
        let line = live::Listener::open(&folder.0, |_| Err(String::new())).expect("open");
        let other = Workspace::open(&folder.0).expect("a game");
        assert!(other.restored().is_empty());
        drop(line);
        let other = Workspace::open(&folder.0).expect("a game");
        assert_eq!(other.restored(), [SCENE]);
    }

    /// "先輩" as GBK has it.
    const GBK: &[u8] = b"## start\n\n\xcf\xc8\xdd\x85\n";

    #[test]
    fn a_file_that_is_no_text_is_one_problem_not_the_end() {
        let (folder, game) = game("gbk");
        drop(game);
        fs::write(folder.0.join("scenes/b.scene.md"), GBK).expect("written");
        let mut game = Workspace::open(&folder.0).expect("a game all the same");
        let found = |game: &Workspace| {
            let found = game.report().diagnostics.iter();
            let found = found.filter(|found| found.message.contains("not UTF-8"));
            found
                .map(|found| (found.file.clone(), found.line))
                .collect::<Vec<_>>()
        };
        assert_eq!(found(&game), [("scenes/b.scene.md".to_owned(), 3)]);
        assert!(game.project().scene("a").is_some());
        assert!(game.has("scenes/b.scene.md") && game.text("scenes/b.scene.md").is_none());
        assert!(game.sync().expect("read").is_empty(), "it is known");

        // Once it is saved as it should be, it is there.
        folder.write("scenes/b.scene.md", "## start\n\n先輩\n");
        let changes = game.sync().expect("read");
        assert!(changes.listing && changes.files == ["scenes/b.scene.md"]);
        assert!(found(&game).is_empty() && game.project().scene("b").is_some());

        // And it can go again.
        fs::write(folder.0.join("scenes/b.scene.md"), GBK).expect("written");
        assert_eq!(game.sync().expect("read").files, ["scenes/b.scene.md"]);
        assert_eq!(found(&game).len(), 1);
        assert!(game.project().scene("b").is_none());
        // The player gets the rest.
        ProjectBundle::new(&game.source()).expect("a bundle");
    }

    #[test]
    fn edits_do_not_replace_what_is_no_text_unasked() {
        for keep in [Keep::Mine, Keep::Disk] {
            let (folder, mut game) = game(&format!("gbk-{keep:?}"));
            game.edit(SCENE, "Mine.\n").expect("edited");
            let path = folder.0.join(SCENE);
            fs::write(&path, GBK).expect("written");
            assert!(matches!(game.save(SCENE), Err(WorkspaceError::Conflict(_))));
            assert_eq!(fs::read(&path).expect("bytes"), GBK);
            game.sync().expect("read");
            assert_eq!(game.conflicts().collect::<Vec<_>>(), [SCENE]);
            game.resolve(SCENE, keep).expect("settled");
            let recovered = fs::read_dir(folder.0.join(".cache/recovered")).expect("a folder");
            let recovered = recovered.map(|entry| entry.expect("a file").path()).next();
            let recovered = fs::read(recovered.expect("a file")).expect("bytes");
            let now = fs::read(&path).expect("bytes");
            match keep {
                Keep::Mine => assert!(now == b"Mine.\n" || now == b"Mine.\r\n"),
                Keep::Disk => assert_eq!(now, GBK),
            }
            assert_eq!(recovered == GBK, keep == Keep::Mine);
            assert_eq!(game.text(SCENE).is_some(), keep == Keep::Mine);
            assert_eq!(game.conflicts().count(), 0);
        }
    }

    #[test]
    fn a_version_that_cannot_be_written_is_not_lost() {
        let (folder, mut game) = game("read-only");
        game.edit(SCENE, "Mine.\n").expect("edited");
        folder.write(SCENE, "Theirs.\n");
        game.sync().expect("read");
        let path = folder.0.join(SCENE);
        let set = |readonly| {
            let mut permissions = fs::metadata(&path).expect("a file").permissions();
            permissions.set_readonly(readonly);
            fs::set_permissions(&path, permissions).expect("set");
        };
        set(true);
        game.resolve(SCENE, Keep::Mine)
            .expect_err("it is read-only");
        set(false);
        assert_eq!(game.text(SCENE), Some("Mine.\n"));
        assert_eq!(game.conflicts().collect::<Vec<_>>(), [SCENE]);
        assert_eq!(unsaved(&folder), 1);
        game.resolve(SCENE, Keep::Mine).expect("settled");
        assert_eq!(folder.read(SCENE).trim_end(), "Mine.");
    }

    #[test]
    fn a_picture_that_is_drawn_again_is_heard_of() {
        made_again("picture", "assets/bg/hill.png");
        made_again("model", "assets/models/rin.inp");
    }

    fn made_again(name: &str, picture: &str) {
        let (folder, mut game) = game(name);
        folder.write(picture, "one");
        let changes = game.sync().expect("read");
        assert!(changes.listing && changes.files.is_empty(), "it is new");
        assert!(game.copies().is_empty());
        folder.write(picture, "another");
        let changes = game.sync().expect("read");
        assert_eq!(
            (changes.files, changes.listing),
            (vec![picture.to_owned()], false)
        );
        let copy = game.copies()[picture].clone();
        assert_eq!(folder.read(&copy), "another");
        assert!(game.sync().expect("read").is_empty());
        fs::remove_file(folder.0.join(picture)).expect("removed");
        assert!(game.sync().expect("read").listing);
        assert!(game.copies().is_empty());
        // Once it is back, it is not the one of before.
        folder.write(picture, "a third");
        assert!(game.sync().expect("read").listing);
        assert_ne!(game.copies()[picture], copy);
        assert_eq!(folder.read(&game.copies()[picture]), "a third");
        // Nor is it when the game is opened again.
        let game = Workspace::open(&folder.0).expect("a game");
        assert_eq!(folder.read(&game.copies()[picture]), "a third");
    }

    #[test]
    fn files_come_and_go() {
        let (folder, mut game) = game("files");
        game.create("world/a.md", "# A\n").expect("created");
        assert_eq!(game.project().lore.len(), 1);
        let again = game.create("world/a.md", "");
        assert!(matches!(again, Err(WorkspaceError::Exists(_))));
        for outside in ["../a.md", "world/../../a.md", "C:/a.md", "a.txt", ""] {
            assert!(game.create(outside, "").is_err(), "{outside}");
        }
        game.remove("world/a.md").expect("removed");
        assert!(!folder.0.join("world/a.md").exists());
        assert!(game.project().lore.is_empty());
        assert!(folder.read(".cache/.gitignore").contains('*'));
    }
}
