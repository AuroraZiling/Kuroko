//! The pictures of a stage: read and drawn on threads of their own, kept on
//! the graphics card, and let go when others need the room.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use nsh_gpu::{GpuWaker, wgpu};

use crate::card::Card;

/// How much the pictures of one stage take before the oldest go: some twenty
/// of the size of a 4K screen.
const ROOM: u64 = 768 << 20;
/// Threads that read pictures.
const READERS: usize = 2;

/// One picture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Art {
    /// A file.
    File(String),
    /// The card for one that does not exist.
    Card(Card),
    /// Files over each other, put together on the graphics card.
    Stack(Vec<String>),
}

/// A picture on the graphics card.
#[derive(Debug)]
pub(crate) struct Texture {
    pub(crate) view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes: u64,
}

impl Texture {
    pub(crate) fn aspect(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }
}

/// Rows of RGBA with alpha multiplied in.
#[derive(Debug)]
pub(crate) struct Pixels {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgba: Vec<u8>,
}

type Size = (u32, u32);

struct Job {
    art: Art,
    size: Size,
}

struct Done {
    art: Art,
    size: Size,
    pixels: Result<Pixels, String>,
}

struct Entry {
    texture: Option<Arc<Texture>>,
    /// The size a card was asked for in. Files have one of their own.
    size: Size,
    coming: bool,
    used: u64,
}

pub(crate) struct Shelf {
    entries: HashMap<Art, Entry>,
    jobs: Sender<Job>,
    done: Receiver<Done>,
    /// Jobs that have not come back.
    out: usize,
    turn: u64,
}

impl Shelf {
    /// Reads files that have no address of their own in `root`, none larger
    /// than `largest` on a side, and calls `waker` for each that is there.
    pub(crate) fn new(root: Option<PathBuf>, largest: u32, waker: GpuWaker) -> Self {
        let (jobs, inbox) = channel::<Job>();
        let (outbox, done) = channel();
        let inbox = Arc::new(Mutex::new(inbox));
        for _ in 0..READERS {
            let (inbox, outbox) = (Arc::clone(&inbox), outbox.clone());
            let (root, waker) = (root.clone(), waker.clone());
            let read = move || {
                loop {
                    let job = inbox.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(Job { art, size }) = job else { return };
                    let pixels = make(&art, size, root.as_deref(), largest);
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
        Self {
            entries: HashMap::new(),
            jobs,
            done,
            out: 0,
            turn: 0,
        }
    }

    /// The next picture is about to be drawn: what was used for the last one
    /// may go.
    pub(crate) fn turn(&mut self) {
        self.turn += 1;
        let bytes = |entry: &Entry| entry.texture.as_ref().map_or(0, |texture| texture.bytes);
        let mut taken: u64 = self.entries.values().map(bytes).sum();
        if taken <= ROOM {
            return;
        }
        let mut oldest: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| !entry.coming && entry.used + 1 < self.turn)
            .map(|(art, entry)| (entry.used, bytes(entry), art.clone()))
            .collect();
        oldest.sort_by_key(|(used, ..)| *used);
        for (_, bytes, art) in oldest {
            if taken <= ROOM {
                break;
            }
            self.entries.remove(&art);
            taken -= bytes;
        }
    }

    /// The picture, once it is there. A card is drawn in `size`; the one of
    /// another size stands in until then.
    pub(crate) fn get(&mut self, art: &Art, size: Size) -> Option<Arc<Texture>> {
        let turn = self.turn;
        let size = match art {
            Art::Card(_) => size,
            _ => (0, 0),
        };
        if let Some(entry) = self.entries.get_mut(art) {
            entry.used = turn;
            if entry.size == size || entry.coming {
                return entry.texture.clone();
            }
        }
        let job = Job {
            art: art.clone(),
            size,
        };
        let asked = !matches!(art, Art::Stack(_)) && self.jobs.send(job).is_ok();
        if !asked {
            return None;
        }
        self.out += 1;
        let entry = self.entries.entry(art.clone()).or_insert(Entry {
            texture: None,
            size,
            coming: true,
            used: turn,
        });
        entry.size = size;
        entry.coming = true;
        entry.texture.clone()
    }

    /// Whether the picture is there, or never will be.
    pub(crate) fn settled(&self, art: &Art) -> bool {
        self.entries
            .get(art)
            .is_some_and(|entry| !entry.coming || entry.texture.is_some())
    }

    pub(crate) fn put(&mut self, art: Art, texture: Texture) -> Arc<Texture> {
        let texture = Arc::new(texture);
        let entry = Entry {
            texture: Some(Arc::clone(&texture)),
            size: (0, 0),
            coming: false,
            used: self.turn,
        };
        self.entries.insert(art, entry);
        texture
    }

    /// Takes in what the readers finished. `upload` brings it to the graphics
    /// card.
    pub(crate) fn receive(&mut self, mut upload: impl FnMut(&Pixels) -> Texture) {
        while let Ok(done) = self.done.try_recv() {
            self.shelve(done, &mut upload);
        }
    }

    /// Waits until every picture asked for is there, at most `patience` for
    /// each.
    pub(crate) fn wait(&mut self, patience: Duration, mut upload: impl FnMut(&Pixels) -> Texture) {
        while self.out > 0 {
            match self.done.recv_timeout(patience) {
                Ok(done) => self.shelve(done, &mut upload),
                Err(_) => return,
            }
        }
    }

    fn shelve(&mut self, done: Done, upload: &mut impl FnMut(&Pixels) -> Texture) {
        self.out -= 1;
        let Done { art, size, pixels } = done;
        let Some(entry) = self.entries.get_mut(&art) else {
            return;
        };
        entry.coming = false;
        entry.size = size;
        match pixels {
            Ok(pixels) => entry.texture = Some(Arc::new(upload(&pixels))),
            Err(problem) => log::warn!("a picture of the stage is missing: {problem}"),
        }
    }
}

fn make(art: &Art, size: Size, root: Option<&Path>, largest: u32) -> Result<Pixels, String> {
    match art {
        Art::File(source) => {
            let file = file(source, root);
            read(&file, largest).map_err(|error| format!("{}: {error}", file.display()))
        }
        Art::Card(card) => {
            let fits = |side: u32| side.clamp(1, largest);
            let card = card.draw(fits(size.0), fits(size.1));
            Ok(Pixels {
                width: card.width(),
                height: card.height(),
                rgba: card.take(),
            })
        }
        Art::Stack(_) => Err("a stack is put together by the painter".to_owned()),
    }
}

/// The file `source` names: a `file:` URL, or a path in `root`.
fn file(source: &str, root: Option<&Path>) -> PathBuf {
    let Some(address) = source.strip_prefix("file://") else {
        return root.map_or_else(|| source.into(), |root| root.join(source));
    };
    let mut bytes = Vec::with_capacity(address.len());
    let mut rest = address.as_bytes();
    while let [first, tail @ ..] = rest {
        let code = tail.get(..2).filter(|_| *first == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        match code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            None => {
                bytes.push(*first);
                rest = tail;
            }
        }
    }
    let path = String::from_utf8_lossy(&bytes).into_owned();
    // `/C:/games` is `C:/games`, and `//server/games` stays as it is.
    match path.as_bytes() {
        [b'/', _, b':', ..] => path[1..].into(),
        [b'/', ..] => path.into(),
        _ => format!("//{path}").into(),
    }
}

fn read(file: &Path, largest: u32) -> image::ImageResult<Pixels> {
    let bytes = fs::read(file)?;
    let mut picture = image::load_from_memory(&bytes)?;
    if picture.width().max(picture.height()) > largest {
        picture = picture.thumbnail(largest, largest);
    }
    let mut picture = picture.into_rgba8();
    for pixel in picture.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let seen = |part: u8| ((u32::from(part) * u32::from(alpha) + 127) / 255) as u8;
        pixel.0 = [seen(red), seen(green), seen(blue), alpha];
    }
    Ok(Pixels {
        width: picture.width(),
        height: picture.height(),
        rgba: picture.into_raw(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_name_files() {
        let path = |source| file(source, Some(Path::new("game")));
        assert_eq!(
            path("file:///D:/my%20game/a.png"),
            Path::new("D:/my game/a.png")
        );
        assert_eq!(
            path("file:///home/a/%E5%87%9B.png"),
            Path::new("/home/a/凛.png")
        );
        assert_eq!(
            path("file://server/games/a.png"),
            Path::new("//server/games/a.png")
        );
        assert_eq!(path("file:///a/100%.png"), Path::new("/a/100%.png"));
        assert_eq!(path("assets/a.png"), Path::new("game").join("assets/a.png"));
    }

    #[test]
    fn clear_pixels_have_no_color() {
        let folder = tempfile::tempdir().expect("a folder");
        let path = folder.path().join("a.png");
        let picture = image::RgbaImage::from_fn(4, 2, |x, _| {
            image::Rgba([200, 100, 50, if x < 2 { 0 } else { 128 }])
        });
        picture.save(&path).expect("a picture");
        let pixels = read(&path, 4096).expect("pixels");
        assert_eq!((pixels.width, pixels.height), (4, 2));
        assert_eq!(pixels.rgba[..4], [0, 0, 0, 0]);
        assert_eq!(pixels.rgba[8..12], [100, 50, 25, 128]);
        assert_eq!(read(&path, 2).expect("pixels").width, 2);
        assert!(read(&folder.path().join("b.png"), 2).is_err());
    }
}
