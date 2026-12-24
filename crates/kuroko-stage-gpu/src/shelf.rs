//! The pictures of a stage: read and drawn on threads of their own, kept on
//! the graphics card, and let go when others need the room.

#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
use std::{
    collections::HashMap,
    io::Cursor,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
};

use image::{
    AnimationDecoder, DynamicImage, ImageFormat,
    codecs::{png::PngDecoder, webp::WebPDecoder},
};
use kuroko_model::Model;
use kuroko_project::Offset;
use nsh_gpu::{GpuWaker, wgpu};

use crate::{card::Card, read::Readers};

/// How much the pictures of one stage take before the oldest go: some twenty
/// of the size of a 4K screen. A page has less, as it shares with others.
const ROOM: u64 = if cfg!(target_arch = "wasm32") {
    384 << 20
} else {
    768 << 20
};
/// How much the pictures of one that moves take at most.
const FILM: usize = 128 << 20;

/// One picture.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Art {
    /// A file.
    File(String),
    /// The file of a model, with all the pictures it is cut out of.
    Model(String),
    /// The card for one that does not exist.
    Card(Card),
    /// Files over each other, put together on the graphics card: each with the
    /// number of its picture, for those that have more than one, and with where
    /// it lies on the lowest.
    Stack(Vec<(String, usize, Offset)>),
}

/// A picture on the graphics card.
#[derive(Debug)]
pub(crate) struct Texture {
    pub(crate) view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
    /// How large the picture is in its file.
    pub(crate) drawn: (u32, u32),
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
    /// How large it is in its file: `width` and `height` can be less.
    pub(crate) drawn: (u32, u32),
    pub(crate) rgba: Vec<u8>,
    /// What the browser read, in place of the rows.
    #[cfg(target_arch = "wasm32")]
    pub(crate) bitmap: Option<web_sys::ImageBitmap>,
}

/// A picture that moves, and until when each of its pictures is seen, in
/// seconds.
pub(crate) type Film<T> = Vec<(T, f64)>;

pub(crate) type Size = (u32, u32);

pub(crate) struct Job {
    pub(crate) art: Art,
    pub(crate) size: Size,
}

pub(crate) struct Done {
    pub(crate) art: Art,
    pub(crate) size: Size,
    pub(crate) made: Result<Made, String>,
}

/// What a reader made of a file.
pub(crate) struct Made {
    /// One picture, those of one that moves, or all of a model.
    pub(crate) film: Film<Pixels>,
    pub(crate) model: Option<Box<dyn Model>>,
}

impl From<Film<Pixels>> for Made {
    fn from(film: Film<Pixels>) -> Self {
        Self { film, model: None }
    }
}

struct Entry {
    /// More than one of a file that moves, and of a model.
    film: Film<Arc<Texture>>,
    model: Option<Box<dyn Model>>,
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
    readers: Readers,
    done: Receiver<Done>,
    /// Jobs that have not come back.
    out: usize,
    turn: u64,
}

/// A model of somebody's own, and the pictures that everybody with this model
/// shares.
pub(crate) type Doll = (Box<dyn Model>, Vec<Arc<Texture>>);

impl Shelf {
    /// Reads files that have no address of their own in `root`, none larger
    /// than `largest` on a side, and calls `waker` for each that is there.
    pub(crate) fn new(
        root: Option<PathBuf>,
        largest: u32,
        waker: GpuWaker,
        models: kuroko_model::Readers,
    ) -> Self {
        let (outbox, done) = channel();
        Self {
            entries: HashMap::new(),
            readers: Readers::new(root, largest, waker, outbox, models),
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
        let asked = !matches!(art, Art::Stack(_)) && self.readers.ask(job);
        if !asked {
            return None;
        }
        self.out += 1;
        let entry = self.entries.entry(art.clone()).or_insert(Entry {
            film: Vec::new(),
            model: None,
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

    /// The width over the height of a model that is there, at rest.
    pub(crate) fn shape(&self, art: &Art) -> Option<f32> {
        let model = self.entries.get(art)?.model.as_ref()?;
        let bounds = model.about().bounds;
        Some(bounds.width / bounds.height.max(1e-3))
    }

    /// Whether a model is there, or on its way.
    pub(crate) fn has_model(&self, art: &Art) -> bool {
        let entry = self.entries.get(art);
        entry.is_some_and(|entry| entry.coming || entry.model.is_some())
    }

    /// A model that is there, with its pictures; another one each time.
    pub(crate) fn model(&self, file: &str) -> Option<Doll> {
        let entry = self.entries.get(&Art::Model(file.to_owned()))?;
        let pictures = entry.film.iter().map(|(texture, _)| Arc::clone(texture));
        Some((entry.model.as_ref()?.again(), pictures.collect()))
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
            model: None,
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
    #[cfg(not(target_arch = "wasm32"))]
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
        let Done { art, size, made } = done;
        let Some(entry) = self.entries.get_mut(&art) else {
            return;
        };
        entry.coming = false;
        entry.size = size;
        match made {
            Ok(Made { film, model }) => {
                let film = film.into_iter();
                let film = film.map(|(pixels, end)| (Arc::new(upload(&pixels)), end));
                entry.film = film.collect();
                entry.model = model;
            }
            Err(problem) => log::warn!("a picture of the stage is missing: {problem}"),
        }
    }
}

/// A card as large as it was asked for.
pub(crate) fn drawn(card: &Card, size: Size, largest: u32) -> Pixels {
    let fits = |side: u32| side.clamp(1, largest);
    let card = card.draw(fits(size.0), fits(size.1));
    Pixels {
        width: card.width(),
        height: card.height(),
        drawn: (card.width(), card.height()),
        rgba: card.take(),
        #[cfg(target_arch = "wasm32")]
        bitmap: None,
    }
}

/// The picture of a file, or the pictures of one that moves.
pub(crate) fn decode(bytes: &[u8], largest: u32) -> image::ImageResult<Film<Pixels>> {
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
    Ok(vec![(pixels(picture, largest, false), 0.0)])
}

/// One of the pictures that a model is cut out of.
pub(crate) fn cut(texture: kuroko_model::Texture, largest: u32) -> Result<Pixels, String> {
    let (picture, premultiplied) = match texture {
        kuroko_model::Texture::File {
            bytes,
            premultiplied,
        } => {
            let picture = image::load_from_memory(&bytes);
            (picture.map_err(|error| error.to_string())?, premultiplied)
        }
        kuroko_model::Texture::Pixels {
            width,
            height,
            rgba,
        } => {
            let picture = image::RgbaImage::from_raw(width, height, rgba);
            let picture = picture.ok_or("a picture has too few pixels")?;
            (DynamicImage::ImageRgba8(picture), false)
        }
    };
    Ok(pixels(picture, largest, premultiplied))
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
        let pixels = pixels(picture, largest, false);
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

fn pixels(mut picture: DynamicImage, largest: u32, premultiplied: bool) -> Pixels {
    let drawn = (picture.width(), picture.height());
    if picture.width().max(picture.height()) > largest {
        picture = picture.thumbnail(largest, largest);
    }
    let mut picture = picture.into_rgba8();
    for pixel in picture.pixels_mut().filter(|_| !premultiplied) {
        let [red, green, blue, alpha] = pixel.0;
        let seen = |part: u8| ((u32::from(part) * u32::from(alpha) + 127) / 255) as u8;
        pixel.0 = [seen(red), seen(green), seen(blue), alpha];
    }
    Pixels {
        width: picture.width(),
        height: picture.height(),
        drawn,
        rgba: picture.into_raw(),
        #[cfg(target_arch = "wasm32")]
        bitmap: None,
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
}
