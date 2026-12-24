//! Reads and draws the pictures of a stage on threads of their own.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Sender, channel},
    },
    thread,
};

use kuroko_files::Archive;
use nsh_gpu::GpuWaker;

use crate::shelf::{Art, Done, Film, Job, Pixels, Size, decode, drawn};

/// Threads that read pictures.
const READERS: usize = 2;

/// Whoever brings the pictures.
pub(crate) struct Readers(Sender<Job>);

impl Readers {
    /// They look for files that have no address of their own in `root`, put
    /// what they have into `outbox` and call `waker`.
    pub(crate) fn new(
        root: Option<PathBuf>,
        largest: u32,
        waker: GpuWaker,
        outbox: Sender<Done>,
    ) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let inbox = Arc::new(Mutex::new(inbox));
        for _ in 0..READERS {
            let (inbox, outbox) = (Arc::clone(&inbox), outbox.clone());
            let (root, waker) = (root.clone(), waker.clone());
            let read = move || {
                let mut archives = Vec::new();
                loop {
                    let job = inbox.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(Job { art, size }) = job else { return };
                    let pixels = make(&art, size, root.as_deref(), largest, &mut archives);
                    if outbox.send(Done { art, size, pixels }).is_err() {
                        return;
                    }
                    waker.wake();
                }
            };
            let thread = thread::Builder::new().name("kuroko pictures".to_owned());
            if let Err(error) = thread.spawn(read) {
                log::error!("no thread to read pictures: {error}");
            }
        }
        Self(jobs)
    }

    /// Whether somebody takes the job.
    pub(crate) fn ask(&self, job: Job) -> bool {
        self.0.send(job).is_ok()
    }
}

fn make(
    art: &Art,
    size: Size,
    root: Option<&Path>,
    largest: u32,
    archives: &mut Vec<Archive>,
) -> Result<Film<Pixels>, String> {
    match art {
        Art::File(source) => {
            let bytes = kuroko_files::read(source, root, archives);
            let read = bytes
                .map_err(Into::into)
                .and_then(|bytes| decode(&bytes, largest));
            read.map_err(|error| format!("{source}: {error}"))
        }
        Art::Card(card) => Ok(vec![(drawn(card, size, largest), 0.0)]),
        Art::Stack(_) => Err("a stack is put together by the painter".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_read_from_files_and_archives() {
        let folder = tempfile::tempdir().expect("a folder");
        let picture = folder.path().join("a.png");
        image::RgbaImage::new(3, 1).save(&picture).expect("saved");
        let archive = folder.path().join("assets.pack");
        let files = [("assets/bg/a.png".to_owned(), picture)].into();
        Archive::write(&archive, &files).expect("an archive");
        let packed = format!("{}#assets/bg/a.png", kuroko_files::url(&archive));
        let mut archives = Vec::new();
        for (source, there) in [("a.png", true), (&packed, true), ("b.png", false)] {
            let art = Art::File(source.to_owned());
            let made = make(&art, (0, 0), Some(folder.path()), 4096, &mut archives);
            assert_eq!(made.ok().map(|made| made[0].0.width), there.then_some(3));
        }
        assert_eq!(archives.len(), 1);
    }
}
