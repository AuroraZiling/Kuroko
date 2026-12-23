//! An open game: its files as they are on disk, the edits that are not saved
//! yet, and what both together say.
//!
//! The disk is the source of truth. A file nobody is editing takes over what
//! other programs write to it. One with unsaved edits keeps them, and says
//! that there is another version until its writer picks one; the version that
//! loses is kept in `.cache/recovered`.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use kuroko_project::{
    CheckReport, DirSource, LoadError, LoadedProject, MANIFEST_FILE, Project, ProjectSource,
    SourceError, check,
};
use kuroko_script::Diagnostic;
use kuroko_tools::{
    cache::{self, CACHE},
    fault, files,
};
use serde::Serialize;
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

/// The files that are not read here, and what tells two versions of one apart.
type Others = BTreeMap<String, Option<Stamp>>;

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
    /// Everything that is not text, or not the game's to read.
    others: Others,
    /// Where the current version of a picture is, when it was replaced.
    copies: BTreeMap<String, String>,
    /// How many texts of other programs were taken in since the game was opened.
    taken: u32,
    loaded: LoadedProject,
    report: CheckReport,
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
fn is_text(path: &str) -> bool {
    matches!(path, MANIFEST_FILE | "theme.json" | "ui/extensions.json")
        || (path.starts_with("characters/") && path.ends_with(".yaml"))
        || (path.starts_with("world/") && path.ends_with(".md"))
        || (path.starts_with("locales/") && path.ends_with(".json"))
        || (path.starts_with("scenes/") && path.ends_with(".scene.md"))
}

impl Workspace {
    /// Opens the game in `root`.
    pub fn open(root: &Path) -> Result<Self, WorkspaceError> {
        let source = DirSource::new(root)?;
        let mut texts = BTreeMap::new();
        let mut others = Others::new();
        for path in source.files() {
            if is_text(&path) {
                let (encoding, disk) = Encoding::read(&source.read_text(&path)?);
                let file = TextFile {
                    encoding,
                    disk,
                    ..TextFile::default()
                };
                texts.insert(path, file);
            } else {
                let stamp = pictures::stamp(&root.join(&path));
                others.insert(path, stamp);
            }
        }
        let files = Files {
            texts: &texts,
            others: &others,
        };
        let loaded = Project::load(&files)?;
        let report = check(&loaded);
        pictures::clear(&root.join(CACHE));
        let mut workspace = Self {
            root: root.to_owned(),
            texts,
            others,
            copies: BTreeMap::new(),
            taken: 0,
            loaded,
            report,
            broken: None,
        };
        workspace.copy_replaced();
        Ok(workspace)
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
        self.texts.contains_key(file) || self.others.contains_key(file)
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
        let now = read(&path);
        // A file that is not there any more is written again only on purpose.
        if now.as_ref().map(|(_, text)| text) != Some(&entry.disk)
            && now.as_ref().map(|(_, text)| text) != Some(draft)
        {
            entry.other = Some(now.map(|(_, text)| text));
            return Err(WorkspaceError::Conflict(file.to_owned()));
        }
        write(&path, file, &entry.encoding.write(draft))?;
        entry.disk = entry.draft.take().unwrap_or_default();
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
        let entry = self.entry(file)?;
        entry.other = None;
        match (keep, other) {
            (Keep::Mine, other) => {
                let mine = entry.draft.take().unwrap_or_else(|| entry.disk.clone());
                entry.disk = other.unwrap_or_default();
                write(&path, file, &entry.encoding.write(&mine))?;
                entry.disk = mine;
            }
            (Keep::Disk, Some(other)) => {
                entry.draft = None;
                entry.disk = other;
            }
            (Keep::Disk, None) => {
                self.texts.remove(file);
            }
        }
        self.reload();
        Ok(())
    }

    /// Reads the disk again after other programs wrote to it.
    pub fn sync(&mut self) -> Result<Changes, WorkspaceError> {
        let source = DirSource::new(&self.root)?;
        let mut changes = Changes::default();
        let mut others = Others::new();
        let mut seen = BTreeSet::new();
        for path in source.files() {
            if !is_text(&path) {
                let stamp = pictures::stamp(&self.root.join(&path));
                others.insert(path, stamp);
                continue;
            }
            // A file another program is about to finish comes with its next change.
            let Some((encoding, text)) = read(&self.root.join(&path)) else {
                seen.insert(path);
                continue;
            };
            seen.insert(path.clone());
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
        let error = |error| WorkspaceError::Io {
            path: file.to_owned(),
            error,
        };
        let kept = cache::recovered(&self.root, file).map_err(error)?;
        files::replace(&kept, text.as_bytes()).map_err(error)
    }

    fn entry(&mut self, file: &str) -> Result<&mut TextFile, WorkspaceError> {
        let entry = self.texts.get_mut(file);
        entry.ok_or_else(|| WorkspaceError::NoSuchFile(file.to_owned()))
    }

    fn reload(&mut self) {
        let files = Files {
            texts: &self.texts,
            others: &self.others,
        };
        let read = fault::caught(|| {
            Project::load(&files).map(|loaded| {
                let report = check(&loaded);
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

fn read(path: &Path) -> Option<(Encoding, String)> {
    fs::read_to_string(path)
        .ok()
        .map(|text| Encoding::read(&text))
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
    others: &'a Others,
}

impl ProjectSource for Files<'_> {
    fn files(&self) -> Vec<String> {
        let mut files: Vec<_> = self
            .texts
            .keys()
            .chain(self.others.keys())
            .cloned()
            .collect();
        files.sort();
        files
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        let file = self.texts.get(path);
        file.map(|file| file.text().to_owned())
            .ok_or_else(|| SourceError::NotFound(path.to_owned()))
    }
}

#[cfg(test)]
pub(crate) mod tests {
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

    #[test]
    fn a_picture_that_is_drawn_again_is_heard_of() {
        let (folder, mut game) = game("picture");
        let picture = "assets/bg/hill.png";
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
