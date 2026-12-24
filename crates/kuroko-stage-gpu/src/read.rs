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

use crate::shelf::{Art, Done, Job, Made, Size, cut, decode, drawn};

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
        models: kuroko_model::Readers,
    ) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let inbox = Arc::new(Mutex::new(inbox));
        for _ in 0..READERS {
            let (inbox, outbox) = (Arc::clone(&inbox), outbox.clone());
            let (root, waker, models) = (root.clone(), waker.clone(), models.clone());
            let read = move || {
                let mut archives = Vec::new();
                loop {
                    let job = inbox.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(Job { art, size }) = job else { return };
                    let made = make(&art, size, root.as_deref(), largest, &mut archives, &models);
                    if outbox.send(Done { art, size, made }).is_err() {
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
    models: &kuroko_model::Readers,
) -> Result<Made, String> {
    match art {
        Art::File(source) => {
            let bytes = kuroko_files::read(source, root, archives);
            let read = bytes
                .map_err(Into::into)
                .and_then(|bytes| decode(&bytes, largest));
            read.map(Made::from)
                .map_err(|error| format!("{source}: {error}"))
        }
        Art::Model(source) => {
            let read = |file: &str| {
                let bytes = kuroko_files::read(file, root, archives);
                bytes.map_err(|error| error.to_string())
            };
            let model = models.read(source, read);
            let mut model = model.map_err(|error| error.to_string())?;
            let textures = model.take_textures().into_iter();
            let film = textures.map(|texture| Ok((cut(texture, largest)?, 0.0)));
            let film: Result<_, String> = film.collect();
            Ok(Made {
                film: film.map_err(|error| format!("{source}: {error}"))?,
                model: Some(model),
            })
        }
        Art::Card(card) => Ok(vec![(drawn(card, size, largest), 0.0)].into()),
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
            let root = Some(folder.path());
            let made = make(&art, (0, 0), root, 4096, &mut archives, &Default::default());
            let width = made.ok().map(|made| made.film[0].0.width);
            assert_eq!(width, there.then_some(3));
        }
        assert_eq!(archives.len(), 1);
    }
}
