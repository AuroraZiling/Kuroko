//! Reading the next sounds before they are asked for.

use std::{
    collections::HashMap,
    io,
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{self, Sender},
    },
};

use crate::native::{SoundFile, SoundSource};

/// Longer files are music and ambience. Those are read when they start, and
/// would only fill the memory before.
const LONGEST: u64 = 4 * 1024 * 1024;

/// The files of the next beats, read on a thread of their own, so that a voice
/// starts with its line however slow the disk is.
pub(crate) struct Ahead {
    source: Arc<SoundSource>,
    /// The files asked for last: `None` until one is read, and for one that
    /// cannot be or is too long.
    files: Files,
    reader: Option<Sender<String>>,
}

type Files = Arc<Mutex<HashMap<String, Option<Arc<[u8]>>>>>;

impl Ahead {
    pub(crate) fn new(source: SoundSource) -> Self {
        Self {
            source: Arc::new(source),
            files: Files::default(),
            reader: None,
        }
    }

    /// The sound at `path`, from memory where it was read in time.
    pub(crate) fn open(&self, path: &str) -> io::Result<SoundFile> {
        let read = lock(&self.files).get(path).cloned().flatten();
        read.map_or_else(|| (self.source)(path), |bytes| Ok(SoundFile::Bytes(bytes)))
    }

    /// Reads these files, and lets go of all others.
    pub(crate) fn read(&mut self, paths: &[String]) {
        let new: Vec<_> = {
            let mut files = lock(&self.files);
            files.retain(|path, _| paths.contains(path));
            let new = paths.iter().filter(|path| !files.contains_key(*path));
            let new: Vec<_> = new.cloned().collect();
            files.extend(new.iter().map(|path| (path.clone(), None)));
            new
        };
        if new.is_empty() {
            return;
        }
        let reader = self
            .reader
            .get_or_insert_with(|| start(Arc::clone(&self.source), Arc::clone(&self.files)));
        for path in new {
            // Without the thread, sounds are read when they play.
            _ = reader.send(path);
        }
    }
}

fn lock(files: &Files) -> std::sync::MutexGuard<'_, HashMap<String, Option<Arc<[u8]>>>> {
    files.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The thread that reads; it ends with the sender.
fn start(source: Arc<SoundSource>, files: Files) -> Sender<String> {
    let (sender, asked) = mpsc::channel::<String>();
    let read = move || {
        for path in asked {
            // The story may have gone another way since.
            if !lock(&files).contains_key(&path) {
                continue;
            }
            // Playing the file says what is wrong with it.
            let bytes = bytes(&source, &path).ok().flatten();
            if let Some(file) = lock(&files).get_mut(&path) {
                *file = bytes;
            }
        }
    };
    let thread = std::thread::Builder::new().name("kuroko-sounds".to_owned());
    if let Err(error) = thread.spawn(read) {
        log::warn!("sounds are not read ahead: {error}");
    }
    sender
}

fn bytes(source: &SoundSource, path: &str) -> io::Result<Option<Arc<[u8]>>> {
    Ok(match source(path)? {
        SoundFile::Bytes(bytes) => Some(bytes),
        SoundFile::Path(file) if std::fs::metadata(&file)?.len() > LONGEST => None,
        SoundFile::Path(file) => Some(std::fs::read(file)?.into()),
    })
}
