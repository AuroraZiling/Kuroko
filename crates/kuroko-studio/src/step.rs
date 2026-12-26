//! Something done to several files of the game at once, with a way back.
//!
//! Texts and pictures change together when a picture is given another name or a
//! drawing is taken in. The files are looked at before that and after it, so
//! whatever does it need not say what it wrote: where it fails half way
//! everything is as it was, and later the whole of it is taken back or done
//! again, unless one of the files has been changed since.

use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

use kuroko_project::{DirSource, ProjectSource as _};
use kuroko_tools::{cache, files};

use crate::{
    pictures::{self, Stamp},
    workspace::is_text,
};

/// What a file is at some time.
#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    Gone,
    /// The bytes of a text.
    Text(Vec<u8>),
    /// Anything else, by when it was written and how long it is, and where a
    /// copy of it is once it is not in its place any more.
    Other {
        stamp: Stamp,
        kept: Option<PathBuf>,
    },
}

impl State {
    fn is(&self, there: &Self) -> bool {
        match (self, there) {
            (Self::Other { stamp, .. }, Self::Other { stamp: other, .. }) => stamp == other,
            _ => self == there,
        }
    }
}

/// What a file was before the step, and after it.
#[derive(Debug)]
struct Changed {
    file: String,
    before: State,
    after: State,
}

/// What was done to files of the game in one go.
#[derive(Debug)]
pub(crate) struct Step {
    root: PathBuf,
    changed: Vec<Changed>,
    /// Whether the texts it replaces are kept in the cache: they may be somebody
    /// else's, who does not know of the step.
    keeps: bool,
}

/// The files of the game before a step.
pub(crate) struct Before {
    root: PathBuf,
    files: BTreeMap<String, State>,
    kept: BTreeSet<OsString>,
}

impl Before {
    /// Looks at the game at `root`.
    pub(crate) fn look(root: &Path) -> io::Result<Self> {
        Ok(Self {
            root: root.to_owned(),
            files: look(root)?,
            kept: recovered(root),
        })
    }

    /// What was done since; `None` when nothing was.
    pub(crate) fn done(mut self) -> io::Result<Option<Step>> {
        let mut now = look(&self.root)?;
        let kept: Vec<PathBuf> = {
            let folder = recovered_in(&self.root);
            let new = recovered(&self.root).into_iter();
            new.filter(|name| !self.kept.contains(name))
                .map(|name| folder.join(name))
                .collect()
        };
        let mut changed = Vec::new();
        let names: BTreeSet<String> = self.files.keys().chain(now.keys()).cloned().collect();
        for file in names {
            let mut before = self.files.remove(&file).unwrap_or(State::Gone);
            let after = now.remove(&file).unwrap_or(State::Gone);
            if let State::Other { stamp, kept: place } = &mut before {
                // It is kept with the time it was written.
                let end = file.replace('/', "_");
                *place = kept
                    .iter()
                    .find(|kept| {
                        kept.to_string_lossy().ends_with(&end)
                            && pictures::stamp(kept) == Some(*stamp)
                    })
                    .cloned();
            }
            if !before.is(&after) {
                changed.push(Changed {
                    file,
                    before,
                    after,
                });
            }
        }
        let root = self.root;
        let step = Step {
            root,
            changed,
            keeps: false,
        };
        Ok((!step.changed.is_empty()).then_some(step))
    }
}

impl Step {
    /// The choice of one text of `file` over another, as bytes; `None` is no
    /// file. Taking it back puts the other one there.
    pub(crate) fn chosen(
        root: &Path,
        file: String,
        before: Option<Vec<u8>>,
        after: Option<Vec<u8>>,
    ) -> Self {
        let state = |text: Option<Vec<u8>>| text.map_or(State::Gone, State::Text);
        let changed = Changed {
            file,
            before: state(before),
            after: state(after),
        };
        Self {
            root: root.to_owned(),
            changed: vec![changed],
            keeps: true,
        }
    }

    /// The files that it changed.
    pub(crate) fn files(&self) -> impl Iterator<Item = &str> {
        self.changed.iter().map(|changed| changed.file.as_str())
    }

    /// Takes it back, or does it `again`: all of it, or nothing where that
    /// cannot be. What the files are until then is kept.
    pub(crate) fn turn(&mut self, again: bool) -> Result<(), String> {
        let mut plan = Vec::new();
        // By the names the disk lists: it may take two for one.
        let there = look(&self.root).map_err(|error| error.to_string())?;
        for changed in &self.changed {
            let Changed {
                file,
                before,
                after,
            } = changed;
            let (now, then) = if again {
                (before, after)
            } else {
                (after, before)
            };
            let place = files::inside(&self.root, file)
                .ok_or_else(|| format!("`{file}` is not a file of the game"))?;
            if !now.is(there.get(file).unwrap_or(&State::Gone)) {
                return Err(format!("`{file}` was changed since, somewhere else"));
            }
            if let State::Other { kept, .. } = then
                && !kept.as_ref().is_some_and(|kept| kept.is_file())
            {
                return Err(format!("the copy of `{file}` is not in `.cache` any more"));
            }
            plan.push((place, now.clone(), then.clone()));
        }

        let mut undo = Undo::default();
        let done = self.carry_out(&plan, &mut undo);
        match done {
            Ok(states) => {
                for (changed, (now, then)) in self.changed.iter_mut().zip(states) {
                    (changed.before, changed.after) = if again { (now, then) } else { (then, now) };
                }
                Ok(())
            }
            Err(error) => {
                undo.run();
                Err(error.to_string())
            }
        }
    }

    /// What the files were, with where they are kept now, and what they are.
    fn carry_out(
        &self,
        plan: &[(PathBuf, State, State)],
        undo: &mut Undo,
    ) -> io::Result<Vec<(State, State)>> {
        let mut states = Vec::new();
        // All of them make place first: two names can be one for the disk.
        for (changed, (place, now, then)) in self.changed.iter().zip(plan) {
            let mut now = now.clone();
            match &mut now {
                State::Gone => {}
                State::Text(text) => {
                    if self.keeps && !is_kept(&self.root, &changed.file, text) {
                        fs::write(cache::recovered(&self.root, &changed.file)?, &*text)?;
                    }
                    if *then == State::Gone {
                        fs::remove_file(place)?;
                        undo.texts.push((place.clone(), text.clone()));
                    }
                }
                State::Other { kept, .. } => {
                    let copy = cache::recovered(&self.root, &changed.file)?;
                    files::rename(place, &copy)?;
                    undo.moved.push((copy.clone(), place.clone()));
                    *kept = Some(copy);
                }
            }
            states.push((now, then.clone()));
        }
        for ((now, then), (place, ..)) in states.iter_mut().zip(plan) {
            if *then != State::Gone
                && let Some(folder) = place.parent()
            {
                fs::create_dir_all(folder)?;
            }
            match then {
                State::Gone => {}
                State::Text(text) => {
                    files::replace(place, text)?;
                    match now {
                        State::Text(before) => undo.texts.push((place.clone(), before.clone())),
                        _ => undo.made.push(place.clone()),
                    }
                }
                State::Other { stamp, kept } => {
                    let from = kept.as_ref().ok_or(io::ErrorKind::NotFound)?;
                    undo.made.push(place.clone());
                    fs::copy(from, place)?;
                    // A copy has a time of its own on some systems.
                    *stamp = pictures::stamp(place).ok_or(io::ErrorKind::NotFound)?;
                }
            }
        }
        Ok(states)
    }
}

/// How to get back from the middle of a step.
#[derive(Default)]
struct Undo {
    made: Vec<PathBuf>,
    moved: Vec<(PathBuf, PathBuf)>,
    texts: Vec<(PathBuf, Vec<u8>)>,
}

impl Undo {
    /// As much of it as can be: there is nobody left to be told of the rest,
    /// and everything is in `.cache/recovered` too.
    fn run(self) {
        for place in self.made {
            _ = fs::remove_file(place);
        }
        for (copy, place) in self.moved {
            _ = files::rename(&copy, &place);
        }
        for (place, text) in self.texts {
            _ = files::replace(&place, &text);
        }
    }
}

fn state(place: &Path, file: &str) -> State {
    if is_text(file) {
        return fs::read(place).map_or(State::Gone, State::Text);
    }
    pictures::stamp(place).map_or(State::Gone, |stamp| State::Other { stamp, kept: None })
}

fn look(root: &Path) -> io::Result<BTreeMap<String, State>> {
    let source = DirSource::new(root).map_err(|error| io::Error::other(error.to_string()))?;
    let files = source.files().into_iter();
    Ok(files
        .map(|file| {
            let state = state(&root.join(&file), &file);
            (file, state)
        })
        .collect())
}

fn recovered_in(root: &Path) -> PathBuf {
    root.join(cache::CACHE).join(cache::RECOVERED)
}

/// Whether this very text of `file` is kept already: going back and forth between
/// two makes no more of them.
fn is_kept(root: &Path, file: &str, text: &[u8]) -> bool {
    let end = file.replace('/', "_");
    let folder = recovered_in(root);
    recovered(root).iter().any(|name| {
        let kept = folder.join(name);
        name.to_string_lossy().ends_with(&end)
            && fs::metadata(&kept).is_ok_and(|about| about.len() == text.len() as u64)
            && fs::read(&kept).is_ok_and(|kept| kept == text)
    })
}

/// What is kept already.
fn recovered(root: &Path) -> BTreeSet<OsString> {
    let entries = fs::read_dir(recovered_in(root)).into_iter().flatten();
    entries.flatten().map(|entry| entry.file_name()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_taken_back_and_made_again() {
        const FILE: &str = "characters/rin.yaml";
        let version = |text: &str| Some(text.as_bytes().to_vec());
        for (before, after) in [
            (version("theirs\r\n"), version("mine\n")),
            (None, version("mine\n")),
            (version("mine\n"), None),
        ] {
            let game = game();
            let root = game.path();
            let put = |text: &Option<Vec<u8>>| match text {
                Some(text) => fs::write(root.join(FILE), text),
                None => fs::remove_file(root.join(FILE)),
            };
            let there = || fs::read(root.join(FILE)).ok();
            put(&after).expect("decided");
            let mut step = Step::chosen(root, FILE.to_owned(), before.clone(), after.clone());
            step.turn(false).expect("taken back");
            assert_eq!(there(), before);
            // What was there may be somebody else's.
            assert_eq!(recovered(root).len(), usize::from(after.is_some()));
            step.turn(true).expect("made again");
            assert_eq!(there(), after);
            write(root, FILE, "newer");
            assert!(step.turn(false).is_err());
            assert_eq!(there(), version("newer"));
        }
    }

    fn game() -> tempfile::TempDir {
        let game = tempfile::tempdir().expect("a folder");
        let write = |file: &str, text: &str| files::write(&game.path().join(file), text);
        write("assets/bg/hill.png", "old hill").expect("written");
        write("assets/bg/sea.png", "sea").expect("written");
        write("characters/rin.yaml", "id: rin\r\n").expect("written");
        game
    }

    fn all(root: &Path) -> BTreeMap<String, Vec<u8>> {
        let files = DirSource::new(root).expect("a folder").files().into_iter();
        files
            .map(|file| (file.clone(), fs::read(root.join(file)).expect("a file")))
            .collect()
    }

    fn write(root: &Path, file: &str, text: &str) {
        files::write(&root.join(file), text).expect("written");
    }

    /// Gives the hill another picture, takes the sea out, makes a moon and
    /// writes into the card.
    fn change(root: &Path) -> Step {
        let before = Before::look(root).expect("a game");
        for file in ["assets/bg/hill.png", "assets/bg/sea.png"] {
            let kept = cache::recovered(root, file).expect("a place");
            files::rename(&root.join(file), &kept).expect("kept");
        }
        write(root, "assets/bg/hill.png", "a new hill");
        write(root, "assets/bg/moon.png", "moon");
        write(root, "characters/rin.yaml", "id: rin\r\nname: Rin\r\n");
        before.done().expect("a game").expect("something was done")
    }

    #[test]
    fn a_step_is_taken_back_whole_and_done_again() {
        let game = game();
        let root = game.path();
        let before = all(root);
        let mut step = change(root);
        let after = all(root);
        assert_eq!(
            step.files().collect::<Vec<_>>(),
            [
                "assets/bg/hill.png",
                "assets/bg/moon.png",
                "assets/bg/sea.png",
                "characters/rin.yaml"
            ]
        );
        for _ in 0..2 {
            step.turn(false).expect("taken back");
            assert_eq!(all(root), before);
            step.turn(true).expect("done again");
            assert_eq!(all(root), after);
        }
        let nothing = Before::look(root).expect("a game").done();
        assert!(nothing.expect("a game").is_none());
    }

    #[test]
    fn what_was_changed_since_is_not_lost_to_a_step() {
        for (file, text) in [
            ("assets/bg/hill.png", "the hill of somebody else"),
            ("assets/bg/sea.png", "another sea"),
            ("characters/rin.yaml", "id: rin\nname: Rin Aoki\n"),
        ] {
            let game = game();
            let root = game.path();
            let mut step = change(root);
            write(root, file, text);
            let now = all(root);
            let error = step.turn(false).expect_err("it was changed");
            assert!(error.contains(file), "{error}");
            assert_eq!(all(root), now, "{file}");
        }
    }

    #[test]
    fn a_step_that_cannot_be_turned_whole_is_not_begun() {
        let game = game();
        let root = game.path();
        let mut step = change(root);
        let now = all(root);
        fs::remove_dir_all(recovered_in(root)).expect("somebody cleans up");
        assert!(step.turn(false).is_err());
        assert_eq!(all(root), now);
    }

    #[test]
    fn a_step_that_fails_half_way_leaves_everything_as_it_was() {
        let game = game();
        let root = game.path();
        let mut step = change(root);
        let now = all(root);
        // Nobody can write the card, which comes last.
        let card = root.join("characters/rin.yaml");
        let mut permissions = fs::metadata(&card).expect("a card").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&card, permissions.clone()).expect("set");
        assert!(step.turn(false).is_err());
        assert_eq!(all(root), now);
        #[expect(clippy::permissions_set_readonly_false, reason = "it is thrown away")]
        permissions.set_readonly(false);
        fs::set_permissions(&card, permissions).expect("set");
        step.turn(false).expect("taken back");
    }

    #[test]
    fn a_name_in_other_letters_is_taken_back() {
        let game = game();
        let root = game.path();
        let before = all(root);
        let look = Before::look(root).expect("a game");
        let kept = cache::recovered(root, "assets/bg/hill.png").expect("a place");
        files::rename(&root.join("assets/bg/hill.png"), &kept).expect("kept");
        write(root, "assets/bg/Hill.png", "a new hill");
        let mut step = look.done().expect("a game").expect("something was done");
        step.turn(false).expect("taken back");
        assert_eq!(all(root), before);
    }
}
