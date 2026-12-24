//! The pictures of a stage: read and drawn on threads of their own, kept on
//! the graphics card, and let go when others need the room.

use std::{
    collections::HashMap,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::Duration,
};

use image::{
    AnimationDecoder, DynamicImage, ImageFormat,
    codecs::{png::PngDecoder, webp::WebPDecoder},
};
use kuroko_files::Archive;
use nsh_gpu::{GpuWaker, wgpu};

use crate::card::Card;

/// How much the pictures of one stage take before the oldest go: some twenty
/// of the size of a 4K screen.
const ROOM: u64 = 768 << 20;
/// How much the pictures of one that moves take at most.
const FILM: usize = 128 << 20;
/// Threads that read pictures.
const READERS: usize = 2;

/// One picture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Art {
    /// A file.
    File(String),
    /// The card for one that does not exist.
    Card(Card),
    /// Files over each other, put together on the graphics card: each with the
    /// number of its picture, for those that have more than one.
    Stack(Vec<(String, usize)>),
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

/// A picture that moves, and until when each of its pictures is seen, in
/// seconds.
type Film<T> = Vec<(T, f64)>;

type Size = (u32, u32);

struct Job {
    art: Art,
    size: Size,
}

struct Done {
    art: Art,
    size: Size,
    pixels: Result<Film<Pixels>, String>,
}

struct Entry {
    /// More than one of a file that moves.
    film: Film<Arc<Texture>>,
    /// The size a card was asked for in. Files have one of their own.
    size: Size,
    coming: bool,
    used: u64,
}

impl Entry {
    fn texture(&self) -> Option<Arc<Texture>> {
        self.film.first().map(|(texture, _)| Arc::clone(texture))
    }

    fn bytes(&self) -> u64 {
        self.film.iter().map(|(texture, _)| texture.bytes).sum()
    }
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
        let mut taken: u64 = self.entries.values().map(Entry::bytes).sum();
        if taken <= ROOM {
            return;
        }
        let mut oldest: Vec<_> = self
            .entries
            .iter()
            .filter(|(_, entry)| !entry.coming && entry.used + 1 < self.turn)
            .map(|(art, entry)| (entry.used, entry.bytes(), art.clone()))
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
                return entry.texture();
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
            film: Vec::new(),
            size,
            coming: true,
            used: turn,
        });
        entry.size = size;
        entry.coming = true;
        entry.texture()
    }

    /// Which picture of a file that is there is seen `age` seconds after it
    /// began, and at what age it will be another one.
    pub(crate) fn moment(&self, art: &Art, age: f64) -> (usize, Option<f64>) {
        let film = self.entries.get(art).map_or(&[][..], |entry| &entry.film);
        let [_, _, ..] = film else {
            return (0, None);
        };
        let length = film.last().map_or(0.0, |(_, end)| *end).max(0.01);
        let rounds = (age / length).floor().max(0.0);
        let time = age - rounds * length;
        let i = film.partition_point(|(_, end)| *end <= time);
        let i = i.min(film.len() - 1);
        (i, Some(rounds * length + film[i].1))
    }

    /// One picture of a file that is there.
    pub(crate) fn picture(&self, art: &Art, i: usize) -> Option<Arc<Texture>> {
        let (texture, _) = self.entries.get(art)?.film.get(i)?;
        Some(Arc::clone(texture))
    }

    /// Whether the picture is there, or never will be.
    pub(crate) fn settled(&self, art: &Art) -> bool {
        self.entries
            .get(art)
            .is_some_and(|entry| !entry.coming || !entry.film.is_empty())
    }

    pub(crate) fn put(&mut self, art: Art, texture: Texture) -> Arc<Texture> {
        let texture = Arc::new(texture);
        let entry = Entry {
            film: vec![(Arc::clone(&texture), 0.0)],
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
            Ok(film) => {
                let film = film.into_iter();
                let film = film.map(|(pixels, end)| (Arc::new(upload(&pixels)), end));
                entry.film = film.collect();
            }
            Err(problem) => log::warn!("a picture of the stage is missing: {problem}"),
        }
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
        Art::Card(card) => {
            let fits = |side: u32| side.clamp(1, largest);
            let card = card.draw(fits(size.0), fits(size.1));
            let pixels = Pixels {
                width: card.width(),
                height: card.height(),
                rgba: card.take(),
            };
            Ok(vec![(pixels, 0.0)])
        }
        Art::Stack(_) => Err("a stack is put together by the painter".to_owned()),
    }
}

/// The picture of a file, or the pictures of one that moves.
fn decode(bytes: &[u8], largest: u32) -> image::ImageResult<Film<Pixels>> {
    let reader = || Cursor::new(bytes);
    match image::guess_format(bytes) {
        Ok(ImageFormat::Png) => {
            let decoder = PngDecoder::new(reader())?;
            if decoder.is_apng()? {
                return film(decoder.apng()?.into_frames(), largest);
            }
        }
        Ok(ImageFormat::WebP) => {
            let decoder = WebPDecoder::new(reader())?;
            if decoder.has_animation() {
                return film(decoder.into_frames(), largest);
            }
        }
        _ => {}
    }
    let picture = image::load_from_memory(bytes)?;
    Ok(vec![(pixels(picture, largest), 0.0)])
}

/// Every picture of a film, all of them smaller where they would take too much
/// room together.
fn film(frames: image::Frames<'_>, largest: u32) -> image::ImageResult<Film<Pixels>> {
    let mut film: Film<Pixels> = Vec::new();
    let (mut end, mut taken) = (0.0, 0);
    for frame in frames {
        let frame = frame?;
        let (over, under) = frame.delay().numer_denom_ms();
        let delay = f64::from(over) / f64::from(under.max(1)) / 1000.0;
        // As browsers have it: one without a time is not over at once.
        end += if delay < 0.011 { 0.1 } else { delay };
        let picture = DynamicImage::ImageRgba8(frame.into_buffer());
        let largest = match film.first() {
            Some((first, _)) => first.width.max(first.height).min(largest),
            None => largest,
        };
        let pixels = pixels(picture, largest);
        taken += pixels.rgba.len();
        film.push((pixels, end));
        while taken > FILM {
            for (pixels, _) in &mut film {
                halve(pixels);
            }
            taken = film.iter().map(|(pixels, _)| pixels.rgba.len()).sum();
        }
    }
    Ok(film)
}

/// Makes a picture half as large.
fn halve(pixels: &mut Pixels) {
    let (width, height) = (pixels.width, pixels.height);
    let rgba = std::mem::take(&mut pixels.rgba);
    let Some(whole) = image::RgbaImage::from_raw(width, height, rgba) else {
        return;
    };
    let small = image::imageops::thumbnail(&whole, (width / 2).max(1), (height / 2).max(1));
    (pixels.width, pixels.height) = small.dimensions();
    pixels.rgba = small.into_raw();
}

fn pixels(mut picture: DynamicImage, largest: u32) -> Pixels {
    if picture.width().max(picture.height()) > largest {
        picture = picture.thumbnail(largest, largest);
    }
    let mut picture = picture.into_rgba8();
    for pixel in picture.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let seen = |part: u8| ((u32::from(part) * u32::from(alpha) + 127) / 255) as u8;
        pixel.0 = [seen(red), seen(green), seen(blue), alpha];
    }
    Pixels {
        width: picture.width(),
        height: picture.height(),
        rgba: picture.into_raw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_pixels_have_no_color() {
        let picture = image::RgbaImage::from_fn(4, 2, |x, _| {
            image::Rgba([200, 100, 50, if x < 2 { 0 } else { 128 }])
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("a picture");
        let bytes = bytes.into_inner();
        let film = decode(&bytes, 4096).expect("pixels");
        assert_eq!(film.len(), 1);
        let pixels = &film[0].0;
        assert_eq!((pixels.width, pixels.height), (4, 2));
        assert_eq!(pixels.rgba[..4], [0, 0, 0, 0]);
        assert_eq!(pixels.rgba[8..12], [100, 50, 25, 128]);
        assert_eq!(decode(&bytes, 2).expect("pixels")[0].0.width, 2);
        assert!(decode(&bytes[..9], 2).is_err());
    }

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
