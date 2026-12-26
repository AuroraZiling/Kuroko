//! Two versions of one file: what differs, which of them stays, and the ones
//! that are kept in `.cache/recovered`.
//!
//! A decision is made about what somebody looked at. Every comparison therefore
//! says what it [saw](Compared::seen), and whatever acts on it reads the disk
//! again first: when there is something else by then nothing is done, so that no
//! version goes that nobody has seen.

use std::{
    hash::{DefaultHasher, Hasher as _},
    time::UNIX_EPOCH,
};

use imara_diff::{Algorithm, Diff, InternedInput};
use kuroko_project::{AssetKind, check, text_of};
use kuroko_script::Severity;

use super::{
    BTreeSet, CACHE, Diagnostic, Encoding, Files, Path, PathBuf, Project, ProjectSource, Serialize,
    SourceError, TextFile, Workspace, WorkspaceError, cache, fault, files, fs, io, is_text,
    pictures, write,
};
use crate::snapshot::called;

/// Which version of a file its writer keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    /// The one with the unsaved edits.
    Mine,
    /// The one on disk.
    Disk,
}

/// What became of a file when a version of it was chosen, as bytes; `None` is no
/// file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    /// Where the version that lost is, as a path in the game's folder.
    pub kept: Option<String>,
    /// The version that lost.
    pub before: Option<Vec<u8>>,
    /// The one that stays.
    pub after: Option<Vec<u8>>,
}

/// Two versions of a file, side by side.
#[derive(Debug, Clone, Serialize)]
pub struct Compared {
    /// Project-relative path.
    pub file: String,
    /// What was looked at, to act on it with.
    pub seen: String,
    /// What is in the place of the file.
    pub left: Version,
    /// The unsaved edits, or a version that was kept.
    pub right: Version,
    /// What the right one has different, when both are texts: the first of it.
    pub changes: Vec<Change>,
    /// How many there are of those.
    pub count: usize,
}

/// One of two versions.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Version {
    /// What there is of it.
    pub state: VersionState,
    /// Where it can be read, as a path in the game's folder; unsaved edits are
    /// nowhere.
    pub path: Option<String>,
    /// The text, with `\n` line endings.
    pub text: Option<String>,
    /// The first line that is no text, in a file that is none.
    pub line: Option<u32>,
    /// When it was written, in milliseconds since 1970.
    pub at: Option<u64>,
    /// How many bytes it has on disk.
    pub size: Option<u64>,
    /// What is wrong with it.
    pub wrong: Option<Wrong>,
}

/// What there is of a version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VersionState {
    /// The file is not there.
    #[default]
    Gone,
    /// It is a text.
    Text,
    /// It should be a text and is not one.
    Unreadable,
    /// It is a picture, a sound or something else that is no text.
    Media,
}

/// What is wrong with one version of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wrong {
    /// How many errors it has.
    pub count: usize,
    /// The first of them.
    pub first: Option<Diagnostic>,
    /// The first of them in one sentence.
    pub message: String,
    /// Whether the files are no game with it: the last one that could be read
    /// stays on the stage then.
    pub breaks: bool,
}

/// A place where two texts differ.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Change {
    /// The lines of the left one; none where the right one has more.
    pub before: Passage,
    /// The lines of the right one.
    pub after: Passage,
}

/// Some lines of a text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Passage {
    /// The 1-based line of the first, or before which they would be.
    pub line: u32,
    /// Each line in three parts, of which the middle one differs.
    pub lines: Vec<[String; 3]>,
}

/// A version in `.cache/recovered`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kept {
    /// Its name there.
    pub name: String,
    /// Which file it was; `None` when that cannot be told.
    pub file: Option<String>,
    /// `text`, `picture`, `sound`, `video` or `other`.
    pub kind: &'static str,
    /// When it was kept, in milliseconds since 1970.
    pub at: u64,
    /// How many bytes it has.
    pub size: u64,
}

/// More changes than anybody looks through one by one.
const CHANGES: usize = 200;

/// More kept versions than anybody looks through.
const KEPT: usize = 300;

impl Workspace {
    /// The version on disk of a file in conflict, and that with the unsaved
    /// edits. `None` when there is nothing to decide, also because both came to
    /// the same.
    pub fn compare(&mut self, file: &str) -> Result<Option<Compared>, WorkspaceError> {
        let path = self.path(file)?;
        let known = self.texts.get(file);
        if known.is_none_or(|entry| entry.other.is_none()) {
            return Ok(None);
        }
        let (bytes, there) = on_disk(&path, file)?;
        let entry = self.entry(file)?;
        let mine = entry.text().to_owned();
        if let There::Text(encoding, text) = &there
            && *text == mine
        {
            *entry = TextFile {
                encoding: *encoding,
                disk: mine,
                version: entry.version,
                ..TextFile::default()
            };
            self.unread.remove(file);
            self.forget(file);
            self.reload();
            return Ok(None);
        }
        entry.other = Some(there.text().map(str::to_owned));
        let seen = token(&bytes, entry.draft.as_deref(), None);
        let left = self.version_on_disk(file, there);
        let right = self.version_of(file, mine);
        Ok(Some(Compared::new(file, seen, left, right)))
    }

    /// Settles a conflict as somebody decided who `seen` it: the version that
    /// loses goes to `.cache/recovered`, byte for byte.
    pub fn resolve(
        &mut self,
        file: &str,
        keep: Keep,
        seen: &str,
    ) -> Result<Settled, WorkspaceError> {
        let path = self.path(file)?;
        let (bytes, there) = on_disk(&path, file)?;
        let entry = self.entry(file)?;
        let moved = || WorkspaceError::Moved(file.to_owned());
        if entry.other.is_none() {
            return Err(moved());
        }
        if token(&bytes, entry.draft.as_deref(), None) != seen {
            entry.other = Some(there.text().map(str::to_owned));
            return Err(moved());
        }
        let text = entry.text().to_owned();
        let mine = entry.written();
        let settled = match keep {
            Keep::Mine => {
                let kept = self.recover_some(file, bytes.as_deref())?;
                // Nobody has seen what came in the meantime.
                let written = match read_bytes(&path, file) {
                    Ok(now) if now == bytes => write(&path, file, &mine),
                    Ok(_) => Err(moved()),
                    Err(error) => Err(error),
                };
                if let Err(error) = written {
                    // It is still in its place, and a conflict.
                    if let Some(kept) = kept {
                        _ = fs::remove_file(self.root.join(kept));
                    }
                    return Err(error);
                }
                let entry = self.entry(file)?;
                entry.disk = text;
                entry.draft = None;
                entry.other = None;
                self.unread.remove(file);
                Settled {
                    kept,
                    before: bytes,
                    after: Some(mine),
                }
            }
            Keep::Disk => {
                let kept = Some(self.recover(file, &mine)?);
                self.unread.remove(file);
                match there {
                    There::Text(encoding, disk) => {
                        // It is news to whoever has the other text open.
                        self.taken += 1;
                        let version = self.taken;
                        let entry = self.entry(file)?;
                        *entry = TextFile {
                            encoding,
                            disk,
                            version,
                            ..TextFile::default()
                        };
                    }
                    There::Gone => _ = self.texts.remove(file),
                    There::Unreadable(error) => {
                        self.texts.remove(file);
                        self.unread.insert(file.to_owned(), error);
                    }
                }
                Settled {
                    kept,
                    before: Some(mine),
                    after: bytes,
                }
            }
        };
        self.forget(file);
        self.reload();
        Ok(settled)
    }

    /// What is there now, to be held against [`Compared::seen`]: of a file in
    /// conflict, or with `copy` of one that is compared with a kept version.
    pub fn seen(&self, file: &str, copy: Option<&str>) -> Result<String, WorkspaceError> {
        let now = self.current(file);
        let path = self.path(&now)?;
        let copy = copy.map(|copy| self.copy_at(copy)).transpose()?;
        let copy = copy.and_then(|copy| pictures::stamp(&copy));
        if !is_text(&now) {
            return Ok(token_of(&(now, pictures::stamp(&path), copy)));
        }
        let bytes = read_bytes(&path, &now)?;
        let draft = self
            .texts
            .get(&now)
            .and_then(|entry| entry.draft.as_deref());
        Ok(token(&bytes, draft, copy))
    }

    /// The versions in `.cache/recovered`, the latest first.
    pub fn kept_versions(&self) -> Vec<Kept> {
        let names = cache::recovered_names(&self.root);
        let folder = self.root.join(CACHE).join(cache::RECOVERED);
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut kept: Vec<Kept> = entries
            .filter_map(|entry| {
                let about = entry.metadata().ok().filter(fs::Metadata::is_file)?;
                let name = entry.file_name().into_string().ok()?;
                let (at, _) = name.split_once('-')?;
                Some(Kept {
                    at: at.parse().ok()?,
                    file: None,
                    kind: "other",
                    size: about.len(),
                    name,
                })
            })
            .collect();
        kept.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.name.cmp(&a.name)));
        kept.truncate(KEPT);
        for version in &mut kept {
            version.file = (names.get(&version.name).cloned())
                .or_else(|| self.file_called(&version.name))
                .filter(|file| may_come_back(file) && self.path(file).is_ok());
            version.kind = version.file.as_deref().map_or("other", kind_of);
        }
        kept
    }

    /// The one file of the game that a kept version can be of by its name.
    fn file_called(&self, name: &str) -> Option<String> {
        let (_, name) = name.split_once('-')?;
        // A second one of the same moment has a number too.
        let numbered = name.split_once('-').filter(|(number, _)| {
            !number.is_empty() && number.bytes().all(|digit| digit.is_ascii_digit())
        });
        let later = numbered.map(|(_, name)| name);
        let files = self.source().files().into_iter();
        let mut files = files.filter(|file| {
            let flat = file.replace('/', "_");
            flat == name || later == Some(&*flat)
        });
        let file = files.next()?;
        files.next().is_none().then_some(file)
    }

    /// The file of the game as it is now, beside a kept version of it.
    pub fn compare_kept(&self, copy: &str, file: &str) -> Result<Compared, WorkspaceError> {
        let from = self.copy_at(copy)?;
        if !may_come_back(file) {
            return Err(WorkspaceError::Outside(file.to_owned()));
        }
        if self.in_conflict(file) {
            return Err(WorkspaceError::Conflict(file.to_owned()));
        }
        let seen = self.seen(file, Some(copy))?;
        let place = files::slashes(from.strip_prefix(&self.root).unwrap_or(&from));
        if !is_text(file) {
            let now = self.current(file);
            let left = media(&self.path(&now)?, now);
            return Ok(Compared::new(file, seen, left, media(&from, place)));
        }
        let left = match self.texts.get(file) {
            Some(entry) => self.version_of(file, entry.text().to_owned()),
            None => self.version_on_disk(file, on_disk(&self.path(file)?, file)?.1),
        };
        let (_, kept) = on_disk(&from, copy)?;
        let mut right = self.version_there(file, kept);
        right.at_path(&from, place);
        Ok(Compared::new(file, seen, left, right))
    }

    /// Makes a file ready for a kept version to take its place: what is not
    /// saved yet is, so that it can be kept too. What is `seen` afterwards.
    pub fn make_way(
        &mut self,
        copy: &str,
        file: &str,
        seen: &str,
    ) -> Result<String, WorkspaceError> {
        if self.in_conflict(file) {
            return Err(WorkspaceError::Conflict(file.to_owned()));
        }
        if self.seen(file, Some(copy))? != seen {
            return Err(WorkspaceError::Moved(file.to_owned()));
        }
        if self.texts.contains_key(file) {
            self.save(file)?;
        }
        self.seen(file, Some(copy))
    }

    /// Puts a kept version back into its place. What is there goes to
    /// `.cache/recovered`: where, as a path in the game's folder. The disk is to
    /// be read again after that.
    pub fn put_back(
        &self,
        copy: &str,
        file: &str,
        seen: &str,
    ) -> Result<Option<String>, WorkspaceError> {
        let from = self.copy_at(copy)?;
        if !may_come_back(file) {
            return Err(WorkspaceError::Outside(file.to_owned()));
        }
        let unsaved = self
            .texts
            .get(file)
            .is_some_and(|entry| entry.draft.is_some());
        if unsaved || self.in_conflict(file) {
            return Err(WorkspaceError::Conflict(file.to_owned()));
        }
        let moved = || WorkspaceError::Moved(file.to_owned());
        let to = self.path(file)?;
        let failed = |error| WorkspaceError::Io {
            path: file.to_owned(),
            error,
        };
        if is_text(file) {
            let there = read_bytes(&to, file)?;
            let back = fs::read(&from).map_err(failed)?;
            if there.as_ref() == Some(&back) {
                return Ok(None);
            }
            let kept = self.recover_some(file, there.as_deref())?;
            if self.seen(file, Some(copy))? != seen || read_bytes(&to, file)? != there {
                return Err(moved());
            }
            write(&to, file, &back)?;
            return Ok(kept);
        }
        if self.seen(file, Some(copy))? != seen {
            return Err(moved());
        }
        let now = self.current(file);
        let there = self.path(&now)?;
        let mut kept = None;
        if there.is_file() {
            let place = cache::recovered(&self.root, &now).map_err(failed)?;
            files::rename(&there, &place).map_err(failed)?;
            kept = Some(self.relative(&place));
        }
        // Somebody may have made it just now, under this very name.
        if to.exists() {
            return Err(moved());
        }
        let folder = to.parent().map_or(Ok(()), fs::create_dir_all);
        folder.map_err(failed)?;
        fs::copy(&from, &to).map_err(failed)?;
        Ok(kept)
    }

    fn in_conflict(&self, file: &str) -> bool {
        (self.texts.get(file)).is_some_and(|entry| entry.other.is_some())
    }

    /// What the game has where `file` was: for a picture or a sound that can be
    /// one of another format.
    fn current(&self, file: &str) -> String {
        if is_text(file) || self.has(file) {
            return file.to_owned();
        }
        let now = called(file).and_then(|(kind, key)| self.project().asset(kind, &key));
        now.map_or_else(|| file.to_owned(), str::to_owned)
    }

    /// Where a kept version is.
    fn copy_at(&self, copy: &str) -> Result<PathBuf, WorkspaceError> {
        let folder = self.root.join(CACHE).join(cache::RECOVERED);
        let path = files::inside(&folder, copy).filter(|_| !copy.contains('/'));
        (path.filter(|path| path.is_file()))
            .ok_or_else(|| WorkspaceError::NoSuchFile(copy.to_owned()))
    }

    fn relative(&self, path: &Path) -> String {
        files::slashes(path.strip_prefix(&self.root).unwrap_or(path))
    }

    /// Keeps a version of a file that is about to be lost: where, as a path in
    /// the game's folder.
    pub(super) fn recover(&self, file: &str, bytes: &[u8]) -> Result<String, WorkspaceError> {
        let kept = cache::recovered(&self.root, file)
            .and_then(|kept| files::replace(&kept, bytes).map(|()| self.relative(&kept)));
        kept.map_err(|error| WorkspaceError::Io {
            path: file.to_owned(),
            error,
        })
    }

    fn recover_some(
        &self,
        file: &str,
        bytes: Option<&[u8]>,
    ) -> Result<Option<String>, WorkspaceError> {
        bytes.map(|bytes| self.recover(file, bytes)).transpose()
    }

    /// The file as it is on disk.
    fn version_on_disk(&self, file: &str, there: There) -> Version {
        let mut version = self.version_there(file, there);
        if version.state != VersionState::Gone {
            version.at_path(&self.root.join(file), file.to_owned());
        }
        version
    }

    fn version_there(&self, file: &str, there: There) -> Version {
        match there {
            There::Text(_, text) => self.version_of(file, text),
            There::Gone => Version::default(),
            There::Unreadable(error) => Version {
                state: VersionState::Unreadable,
                line: match error {
                    SourceError::NotText { line, .. } => Some(line),
                    _ => None,
                },
                ..Version::default()
            },
        }
    }

    fn version_of(&self, file: &str, text: String) -> Version {
        Version {
            state: VersionState::Text,
            wrong: self.wrong(file, &text),
            text: Some(text),
            ..Version::default()
        }
    }

    /// What would be wrong with `file` if it was `text`.
    fn wrong(&self, file: &str, text: &str) -> Option<Wrong> {
        let source = With {
            files: Files {
                texts: &self.texts,
                unread: &self.unread,
                others: &self.others,
            },
            file,
            text,
        };
        let read = fault::caught(|| Project::load(&source).map(|loaded| check(&loaded)));
        let (found, breaks) = match read {
            Ok(Ok(report)) => (report.diagnostics, false),
            Ok(Err(error)) => {
                let broken = super::Broken::from(error);
                // The game may be broken by another file.
                let first = broken.diagnostic.filter(|found| found.file == file)?;
                (vec![first], true)
            }
            // It is no fault of the text.
            Err(_) => return None,
        };
        let mut found = found
            .into_iter()
            .filter(|found| found.file == file && found.severity == Severity::Error);
        let first = found.next()?;
        Some(Wrong {
            count: 1 + found.count(),
            message: first.message.clone(),
            first: Some(first),
            breaks,
        })
    }
}

impl Compared {
    fn new(file: &str, seen: String, left: Version, right: Version) -> Self {
        // Beside a file that is gone, or that is no text, all of the other one is
        // a change.
        let (before, after) = (left.text.as_deref(), right.text.as_deref());
        let (changes, count) = match (before, after) {
            (None, None) => Default::default(),
            _ => changes((before.unwrap_or(""), after.unwrap_or(""))),
        };
        Self {
            file: file.to_owned(),
            seen,
            left,
            right,
            changes,
            count,
        }
    }
}

impl Version {
    fn at_path(&mut self, path: &Path, shown: String) {
        let stamp = pictures::stamp(path);
        self.path = Some(shown);
        self.at = stamp.map(|(written, _)| {
            let written = written.duration_since(UNIX_EPOCH).unwrap_or_default();
            written.as_millis() as u64
        });
        self.size = stamp.map(|(_, size)| size);
    }
}

fn media(path: &Path, shown: String) -> Version {
    let mut version = Version::default();
    if path.is_file() {
        version.state = VersionState::Media;
        version.at_path(path, shown);
    }
    version
}

/// Whether a kept version may become the file of the game again.
fn may_come_back(file: &str) -> bool {
    is_text(file) || file.starts_with("assets/")
}

fn kind_of(file: &str) -> &'static str {
    use AssetKind::*;
    if is_text(file) {
        return "text";
    }
    match called(file) {
        Some((Bg | Cg | Mask | Sprite | Face | Prop | Ui, _)) => "picture",
        Some((Bgm | Bgs | Se | Voice, _)) => "sound",
        Some((Video, _)) => "video",
        _ => "other",
    }
}

/// What the disk has for a file.
enum There {
    Text(Encoding, String),
    Gone,
    Unreadable(SourceError),
}

impl There {
    fn text(&self) -> Option<&str> {
        match self {
            Self::Text(_, text) => Some(text),
            _ => None,
        }
    }
}

/// The bytes of a file; `None` when there is none.
fn read_bytes(path: &Path, file: &str) -> Result<Option<Vec<u8>>, WorkspaceError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        // Another program is at it, as it seems.
        Err(error) => Err(WorkspaceError::Source(SourceError::Io {
            path: file.to_owned(),
            message: error.to_string(),
        })),
    }
}

fn on_disk(path: &Path, file: &str) -> Result<(Option<Vec<u8>>, There), WorkspaceError> {
    let bytes = read_bytes(path, file)?;
    let there = match bytes.clone().map(|bytes| text_of(bytes, file)) {
        None => There::Gone,
        Some(Ok(text)) => {
            let (encoding, text) = Encoding::read(&text);
            There::Text(encoding, text)
        }
        Some(Err(error)) => There::Unreadable(error),
    };
    Ok((bytes, there))
}

fn token(bytes: &Option<Vec<u8>>, draft: Option<&str>, copy: Option<pictures::Stamp>) -> String {
    token_of(&(bytes, draft, copy))
}

fn token_of(seen: &impl std::hash::Hash) -> String {
    let mut hasher = DefaultHasher::new();
    seen.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The first changes from one text to another, and how many there are.
fn changes((before, after): (&str, &str)) -> (Vec<Change>, usize) {
    let input = InternedInput::new(before, after);
    let mut diff = Diff::compute(Algorithm::Histogram, &input);
    diff.postprocess_lines(&input);
    let count = diff.hunks().count();
    let line = |token| -> &str { input.interner[token] };
    let changes = diff.hunks().take(CHANGES).map(|hunk| {
        let (from, to) = (hunk.before, hunk.after);
        let old = &input.before[from.start as usize..from.end as usize];
        let new = &input.after[to.start as usize..to.end as usize];
        let old = old.iter().map(|token| line(*token).trim_end_matches('\n'));
        let new = new.iter().map(|token| line(*token).trim_end_matches('\n'));
        // Lines that stand for each other are told apart by their words. What there
        // is more of on one side differs as a whole.
        let paired = old.len().min(new.len());
        let whole = |line: &str| [String::new(), line.to_owned(), String::new()];
        let (more_old, more_new) = (old.clone().skip(paired), new.clone().skip(paired));
        let (mut old, mut new): (Vec<_>, Vec<_>) =
            old.zip(new).map(|(old, new)| parts(old, new)).unzip();
        old.extend(more_old.map(whole));
        new.extend(more_new.map(whole));
        Change {
            before: Passage {
                line: from.start + 1,
                lines: old,
            },
            after: Passage {
                line: to.start + 1,
                lines: new,
            },
        }
    });
    (changes.collect(), count)
}

/// Two lines with what they have in common at both ends set apart.
fn parts(old: &str, new: &str) -> ([String; 3], [String; 3]) {
    let same = old.chars().zip(new.chars()).take_while(|(a, b)| a == b);
    let start: usize = same.map(|(a, _)| a.len_utf8()).sum();
    let ends = old[start..].chars().rev().zip(new[start..].chars().rev());
    let same = ends.take_while(|(a, b)| a == b);
    let end: usize = same.map(|(a, _)| a.len_utf8()).sum();
    let split = |line: &str| {
        let middle = line.len() - end;
        [&line[..start], &line[start..middle], &line[middle..]].map(str::to_owned)
    };
    (split(old), split(new))
}

/// The files of a workspace with another text for one of them.
struct With<'a> {
    files: Files<'a>,
    file: &'a str,
    text: &'a str,
}

impl ProjectSource for With<'_> {
    fn files(&self) -> Vec<String> {
        let mut files: BTreeSet<String> = self.files.files().into_iter().collect();
        files.insert(self.file.to_owned());
        files.into_iter().collect()
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        match path == self.file {
            true => Ok(self.text.to_owned()),
            false => self.files.read_text(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use kuroko_project::MANIFEST_FILE;

    use super::{
        super::tests::{Folder, GBK, MANIFEST, SCENE, game},
        *,
    };

    const PICTURE: &str = "assets/bg/hill.png";

    fn bytes(folder: &Folder, file: &str) -> Vec<u8> {
        fs::read(folder.0.join(file)).expect("a file")
    }

    fn recovered(folder: &Folder) -> usize {
        let kept = fs::read_dir(folder.0.join(".cache/recovered"));
        kept.map_or(0, |kept| kept.count())
    }

    /// The scene with "Mine." in it that is not saved, and "Theirs." on disk.
    fn conflict(name: &str) -> (Folder, Workspace) {
        let (folder, mut game) = game(name);
        game.edit(SCENE, "## start\n\nMine.\n").expect("edited");
        folder.write(SCENE, "## start\n\nTheirs.\n");
        assert_eq!(game.sync().expect("read").conflicts, [SCENE]);
        (folder, game)
    }

    #[test]
    fn a_conflict_is_shown_with_what_differs() {
        let (folder, mut game) = conflict("compare");
        let compared = game.compare(SCENE).expect("read").expect("a conflict");
        assert_eq!(compared.left.text.as_deref(), Some("## start\n\nTheirs.\n"));
        assert_eq!(compared.left.path.as_deref(), Some(SCENE));
        assert_eq!(compared.right.text.as_deref(), Some("## start\n\nMine.\n"));
        assert_eq!(compared.right.path, None);
        assert_eq!(compared.count, 1);
        let line = |words: [&str; 3]| Passage {
            line: 3,
            lines: vec![words.map(str::to_owned)],
        };
        assert_eq!(compared.changes[0].before, line(["", "Theirs", "."]));
        assert_eq!(compared.changes[0].after, line(["", "Mine", "."]));
        assert_eq!(game.seen(SCENE, None).expect("read"), compared.seen);
        // Once both are the same there is nothing left to decide.
        folder.write(SCENE, "## start\n\nMine.\n");
        assert!(game.compare(SCENE).expect("read").is_none());
        assert_eq!((game.conflicts().count(), game.unsaved().count()), (0, 0));
        assert_eq!(recovered(&folder), 0);
    }

    #[test]
    fn a_decision_never_costs_a_version_that_nobody_saw() {
        for keep in [Keep::Mine, Keep::Disk] {
            let (folder, mut game) = conflict(&format!("moved-{keep:?}"));
            let seen = game.compare(SCENE).expect("read").expect("a conflict").seen;
            folder.write(SCENE, "## start\n\nNewer.\n");
            let decided = game.resolve(SCENE, keep, &seen);
            assert!(matches!(decided, Err(WorkspaceError::Moved(_))));
            assert!(folder.read(SCENE).contains("Newer."));
            assert_eq!(game.text(SCENE), Some("## start\n\nMine.\n"));
            assert_eq!(recovered(&folder), 0, "nothing was done");
            // Nor does one that was made before more was written.
            let seen = game.compare(SCENE).expect("read").expect("a conflict").seen;
            game.edit(SCENE, "## start\n\nMine, still.\n")
                .expect("edited");
            assert!(game.resolve(SCENE, keep, &seen).is_err());

            let compared = game.compare(SCENE).expect("read").expect("a conflict");
            assert!(
                compared
                    .left
                    .text
                    .is_some_and(|text| text.contains("Newer."))
            );
            let settled = game.resolve(SCENE, keep, &compared.seen).expect("settled");
            let kept = settled.kept.expect("a version lost");
            let (stays, lost) = match keep {
                Keep::Mine => ("Mine, still.", "Newer."),
                Keep::Disk => ("Newer.", "Mine, still."),
            };
            assert!(folder.read(SCENE).contains(stays) && folder.read(&kept).contains(lost));
            assert!(kept.starts_with(".cache/recovered/"));
            assert!(game.resolve(SCENE, keep, &compared.seen).is_err());
        }
    }

    #[test]
    fn what_loses_is_kept_byte_for_byte() {
        // Theirs has other line endings and a mark, which a text alone loses.
        const THEIRS: &str = "\u{feff}## start\n\nTheirs.\r\n";
        for keep in [Keep::Mine, Keep::Disk] {
            let (folder, mut game) = conflict(&format!("bytes-{keep:?}"));
            folder.write(SCENE, THEIRS);
            let seen = game.compare(SCENE).expect("read").expect("a conflict").seen;
            let settled = game.resolve(SCENE, keep, &seen).expect("settled");
            let mine = b"## start\r\n\r\nMine.\r\n".to_vec();
            let theirs = THEIRS.as_bytes().to_vec();
            let (stays, lost) = match keep {
                Keep::Mine => (mine, theirs),
                Keep::Disk => (theirs, mine),
            };
            assert_eq!(bytes(&folder, SCENE), stays);
            assert_eq!(bytes(&folder, &settled.kept.expect("kept")), lost);
            assert_eq!((settled.before, settled.after), (Some(lost), Some(stays)));
            // The next save writes it as the version that stays is written.
            game.edit(SCENE, "## start\n\nMore.\n").expect("edited");
            game.save(SCENE).expect("saved");
            let marked = bytes(&folder, SCENE).starts_with("\u{feff}".as_bytes());
            assert_eq!(marked, keep == Keep::Disk);
        }
    }

    #[test]
    fn an_editor_that_missed_a_decision_does_not_undo_it() {
        let (folder, mut game) = conflict("missed");
        let before = game.version(SCENE).expect("a file");
        let seen = game.compare(SCENE).expect("read").expect("a conflict").seen;
        game.resolve(SCENE, Keep::Disk, &seen).expect("settled");
        game.edit_from(SCENE, before, "## start\n\nMine, late.\n")
            .expect("edited");
        assert!(matches!(game.save(SCENE), Err(WorkspaceError::Conflict(_))));
        assert!(folder.read(SCENE).contains("Theirs."));
    }

    #[test]
    fn a_file_that_is_gone_or_no_text_is_said_to_be() {
        let (folder, mut game) = conflict("states");
        fs::remove_file(folder.0.join(SCENE)).expect("removed");
        let compared = game.compare(SCENE).expect("read").expect("a conflict");
        assert_eq!(compared.left.state, VersionState::Gone);
        assert!(compared.left.path.is_none());
        assert_eq!(compared.count, 1, "all of the draft is new");
        assert!(compared.changes[0].before.lines.is_empty());
        fs::write(folder.0.join(SCENE), GBK).expect("written");
        // It is something else than what was looked at, although neither is a text.
        assert!(game.resolve(SCENE, Keep::Mine, &compared.seen).is_err());
        let compared = game.compare(SCENE).expect("read").expect("a conflict");
        assert_eq!(compared.left.state, VersionState::Unreadable);
        assert_eq!(compared.left.line, Some(3));
        let settled = game.resolve(SCENE, Keep::Mine, &compared.seen);
        let kept = settled.expect("settled").kept.expect("kept");
        assert_eq!(bytes(&folder, &kept), GBK);
        assert!(folder.read(SCENE).contains("Mine."));
    }

    #[test]
    fn a_version_that_is_no_game_is_known_before_it_is_taken() {
        let (folder, mut game) = game("malformed");
        game.edit(SCENE, "## start\n\nMine.\n").expect("edited");
        let titled = MANIFEST.replace("\"T\"", "\"Mine\"");
        game.edit(MANIFEST_FILE, &titled).expect("edited");
        folder.write(MANIFEST_FILE, "{ \"schema_version\": 1,");
        game.sync().expect("read");
        assert_eq!(game.conflicts().collect::<Vec<_>>(), [MANIFEST_FILE]);
        assert!(game.broken().is_none(), "the edits are what is shown");
        let compared = game.compare(MANIFEST_FILE).expect("read");
        let compared = compared.expect("a conflict");
        let wrong = compared.left.wrong.expect("it is malformed");
        assert!(wrong.breaks && wrong.count == 1 && !wrong.message.is_empty());
        assert!(compared.right.wrong.is_none());

        game.resolve(MANIFEST_FILE, Keep::Disk, &compared.seen)
            .expect("settled");
        assert!(game.broken().is_some());
        assert_eq!(game.project().manifest.title, "Mine", "the last one read");
        assert_eq!(game.unsaved().collect::<Vec<_>>(), [SCENE]);
        assert!(folder.read(SCENE).contains("One."), "that is still to save");
    }

    #[test]
    fn errors_of_one_version_are_not_those_of_the_other() {
        let (folder, mut game) = conflict("errors");
        folder.write(SCENE, "## start\n\n@goto nowhere\n\n@goto nobody\n");
        let compared = game.compare(SCENE).expect("read").expect("a conflict");
        let wrong = compared.left.wrong.expect("there are no such labels");
        assert_eq!((wrong.count, wrong.breaks), (2, false));
        assert_eq!(wrong.first.map(|first| first.line), Some(3));
        assert!(compared.right.wrong.is_none());
    }

    #[test]
    fn a_kept_text_goes_back_to_its_place() {
        let (folder, mut game) = conflict("restore");
        let seen = game.compare(SCENE).expect("read").expect("a conflict").seen;
        game.resolve(SCENE, Keep::Mine, &seen).expect("settled");
        let kept = game.kept_versions();
        assert_eq!(kept.len(), 1);
        assert_eq!(
            (kept[0].file.as_deref(), kept[0].kind),
            (Some(SCENE), "text")
        );
        let copy = &kept[0].name;

        // What nobody saved yet is kept as well.
        game.edit(SCENE, "## start\n\nMine, more.\n")
            .expect("edited");
        let compared = game.compare_kept(copy, SCENE).expect("read");
        assert!(compared.left.text.is_some_and(|text| text.contains("more")));
        assert_eq!(
            compared.right.text.as_deref(),
            Some("## start\n\nTheirs.\n")
        );
        let ready = game.make_way(copy, SCENE, &compared.seen).expect("saved");
        let lost = game.put_back(copy, SCENE, &ready).expect("put back");
        assert!(folder.read(&lost.expect("kept")).contains("Mine, more."));
        assert_eq!(folder.read(SCENE), "## start\n\nTheirs.\n");
        assert_eq!(game.sync().expect("read").files, [SCENE]);
        assert!(
            game.text(SCENE)
                .is_some_and(|text| text.contains("Theirs."))
        );
        // It is there already.
        let seen = game.seen(SCENE, Some(copy)).expect("read");
        assert_eq!(game.put_back(copy, SCENE, &seen).expect("nothing"), None);
        assert_eq!(game.kept_versions().len(), 2);
    }

    #[test]
    fn a_kept_version_never_replaces_what_nobody_saw() {
        let (folder, mut game) = conflict("restore-moved");
        let seen = game.compare(SCENE).expect("read").expect("a conflict").seen;
        game.resolve(SCENE, Keep::Mine, &seen).expect("settled");
        let copy = game.kept_versions().remove(0).name;
        let seen = game.compare_kept(&copy, SCENE).expect("read").seen;
        folder.write(SCENE, "## start\n\nNewer.\n");
        assert!(matches!(
            game.make_way(&copy, SCENE, &seen),
            Err(WorkspaceError::Moved(_))
        ));
        assert!(matches!(
            game.put_back(&copy, SCENE, &seen),
            Err(WorkspaceError::Moved(_))
        ));
        assert!(folder.read(SCENE).contains("Newer."));
        // Nor one that is still to be decided on.
        game.sync().expect("read");
        game.edit(SCENE, "## start\n\nMine.\n").expect("edited");
        folder.write(SCENE, "## start\n\nNewest.\n");
        game.sync().expect("read");
        assert!(matches!(
            game.compare_kept(&copy, SCENE),
            Err(WorkspaceError::Conflict(_))
        ));
        assert!(game.put_back(&copy, SCENE, &seen).is_err());
        assert!(folder.read(SCENE).contains("Newest."));
    }

    #[test]
    fn a_kept_picture_goes_back_to_its_place() {
        let (folder, mut game) = game("restore-picture");
        let kept = cache::recovered(&folder.0, PICTURE).expect("a place");
        fs::write(&kept, "old").expect("written");
        // It has another format by now.
        folder.write("assets/bg/hill.webp", "new");
        game.sync().expect("read");
        let copy = game.kept_versions().remove(0);
        assert_eq!(
            (copy.file.as_deref(), copy.kind),
            (Some(PICTURE), "picture")
        );
        let compared = game.compare_kept(&copy.name, PICTURE).expect("read");
        assert_eq!(compared.left.path.as_deref(), Some("assets/bg/hill.webp"));
        assert_eq!(compared.right.state, VersionState::Media);
        folder.write("assets/bg/hill.webp", "newer");
        assert!(game.put_back(&copy.name, PICTURE, &compared.seen).is_err());
        assert_eq!(folder.read("assets/bg/hill.webp"), "newer");

        let seen = game.compare_kept(&copy.name, PICTURE).expect("read").seen;
        let lost = game.put_back(&copy.name, PICTURE, &seen).expect("put back");
        assert_eq!(folder.read(&lost.expect("kept")), "newer");
        assert_eq!(folder.read(PICTURE), "old");
        assert!(!folder.0.join("assets/bg/hill.webp").exists());
    }

    #[test]
    fn a_kept_version_is_known_by_its_name_where_only_one_file_can_be() {
        let (folder, game) = game("names");
        let kept = |name: &str| folder.write(&format!(".cache/recovered/{name}"), "x");
        kept("1000-scenes_a.scene.md");
        kept("1000-2-scenes_a.scene.md");
        kept("2000-scenes_gone.scene.md");
        kept("no time");
        let versions = game.kept_versions();
        let versions = versions
            .iter()
            .map(|kept| (kept.at, kept.file.as_deref(), kept.kind));
        assert_eq!(
            versions.collect::<Vec<_>>(),
            [
                (2000, None, "other"),
                (1000, Some(SCENE), "text"),
                (1000, Some(SCENE), "text")
            ]
        );
        for outside in ["../../kuroko.json", "..", "a/b", "C:x", "nothing"] {
            assert!(game.compare_kept(outside, SCENE).is_err(), "{outside}");
        }
        let copy = "1000-scenes_a.scene.md";
        for outside in ["../a.md", ".cache/x", "ui/src/App.tsx", "assets/../a.md"] {
            assert!(game.compare_kept(copy, outside).is_err(), "{outside}");
            assert!(game.put_back(copy, outside, "").is_err(), "{outside}");
        }
    }

    #[test]
    fn lines_that_stand_for_each_other_show_their_words() {
        let (found, count) = changes(("a\nb\nc\n", "a\nb\nc\n"));
        assert!(found.is_empty() && count == 0);
        let (found, count) = changes(("先輩、朝だよ。\nx\n", "先輩、夜だよ。\nx\ny\nz\n"));
        assert_eq!(count, 2);
        let line = |words: [&str; 3]| words.map(str::to_owned);
        assert_eq!(found[0].before.lines, [line(["先輩、", "朝", "だよ。"])]);
        assert_eq!(found[0].after.lines, [line(["先輩、", "夜", "だよ。"])]);
        assert_eq!((found[1].before.line, found[1].after.line), (3, 3));
        assert!(found[1].before.lines.is_empty());
        assert_eq!(
            found[1].after.lines,
            [line(["", "y", ""]), line(["", "z", ""])]
        );
        let (found, _) = changes(("aa\n", "a\n"));
        assert_eq!(found[0].before.lines, [line(["a", "a", ""])]);
    }
}
