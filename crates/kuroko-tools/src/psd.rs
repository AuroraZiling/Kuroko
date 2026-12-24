//! Reading the layers of a PSD or PSB file.
//!
//! Photoshop, Clip Studio, Krita, SAI and others write these. What a layer
//! looks like by itself is read: its pixels, its mask, how opaque it is and how
//! it blends. Layers that change the colors of others and effects such as
//! outlines are only known by name.

use std::io::Read as _;

use anyhow::{Context as _, bail};
use image::{Rgba, RgbaImage};

/// Sides longer than this are no picture.
const LONGEST: u32 = 30_000;
/// How deep folders may be in one another.
const DEEPEST: usize = 64;

/// A file with layers.
#[derive(Debug)]
pub struct Psd {
    /// How wide its picture is.
    pub width: u32,
    /// How high its picture is.
    pub height: u32,
    /// From the bottom up.
    pub layers: Vec<Layer>,
}

/// A layer, or a folder of them.
#[derive(Debug)]
pub struct Layer {
    /// What it is called.
    pub name: String,
    /// Whether it is shown.
    pub visible: bool,
    /// What it has that is not drawn: `an effect` or `an adjustment`.
    pub lacks: Option<&'static str>,
    /// The layers in a folder, from the bottom up.
    pub folder: Option<Vec<Layer>>,
    opacity: f32,
    clipped: bool,
    blend: Mode,
    mask: Option<Mask>,
    picture: Option<Piece>,
}

#[derive(Debug)]
struct Mask {
    at: Rect,
    /// What it is outside of `at`, from 0 to 1.
    outside: f32,
    values: Vec<u8>,
}

/// A part of the whole picture.
#[derive(Debug, Clone)]
pub struct Piece {
    /// Where it is.
    pub at: Rect,
    /// Its pixels.
    pub pixels: RgbaImage,
}

/// Where something is, in pixels. `right` and `bottom` are past the last ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(missing_docs, reason = "their names say it")]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    /// How wide it is.
    pub fn width(&self) -> u32 {
        u32::try_from(i64::from(self.right) - i64::from(self.left)).unwrap_or(0)
    }

    /// How high it is.
    pub fn height(&self) -> u32 {
        u32::try_from(i64::from(self.bottom) - i64::from(self.top)).unwrap_or(0)
    }

    /// Whether nothing is in it.
    pub fn is_empty(&self) -> bool {
        self.width() == 0 || self.height() == 0
    }

    /// The smallest one with both.
    #[must_use]
    pub fn with(&self, other: &Self) -> Self {
        match (self.is_empty(), other.is_empty()) {
            (true, _) => *other,
            (_, true) => *self,
            _ => Self {
                left: self.left.min(other.left),
                top: self.top.min(other.top),
                right: self.right.max(other.right),
                bottom: self.bottom.max(other.bottom),
            },
        }
    }

    /// What is in both.
    #[must_use]
    pub fn within(&self, other: &Self) -> Self {
        let both = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        if both.is_empty() {
            Self::default()
        } else {
            both
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let inside = x >= self.left && x < self.right && y >= self.top && y < self.bottom;
        inside.then(|| (y - self.top) as usize * self.width() as usize + (x - self.left) as usize)
    }
}

/// How the colors of a layer and of what is under it become one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Of a folder: as if its layers were in no folder.
    Through,
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    Add,
    Subtract,
    Dodge,
    Burn,
    LinearBurn,
    SoftLight,
    HardLight,
    Difference,
}

impl Mode {
    fn of(key: &[u8]) -> Option<Self> {
        Some(match key {
            b"pass" => Self::Through,
            b"norm" | b"diss" => Self::Normal,
            b"mul " => Self::Multiply,
            b"scrn" => Self::Screen,
            b"over" => Self::Overlay,
            b"dark" => Self::Darken,
            b"lite" => Self::Lighten,
            b"lddg" => Self::Add,
            b"fsub" => Self::Subtract,
            b"div " => Self::Dodge,
            b"idiv" => Self::Burn,
            b"lbrn" => Self::LinearBurn,
            b"sLit" => Self::SoftLight,
            b"hLit" => Self::HardLight,
            b"diff" => Self::Difference,
            _ => return None,
        })
    }

    /// One part of a color over another, each from 0 to 1.
    fn mix(self, under: f32, over: f32) -> f32 {
        let hard = |under: f32, over: f32| match over <= 0.5 {
            true => 2.0 * under * over,
            false => 1.0 - 2.0 * (1.0 - under) * (1.0 - over),
        };
        match self {
            Self::Through | Self::Normal => over,
            Self::Multiply => under * over,
            Self::Screen => under + over - under * over,
            Self::Overlay => hard(over, under),
            Self::HardLight => hard(under, over),
            Self::Darken => under.min(over),
            Self::Lighten => under.max(over),
            Self::Add => (under + over).min(1.0),
            Self::Subtract => (under - over).max(0.0),
            Self::Dodge if over >= 1.0 => 1.0,
            Self::Dodge => (under / (1.0 - over)).min(1.0),
            Self::Burn if over <= 0.0 => 0.0,
            Self::Burn => 1.0 - ((1.0 - under) / over).min(1.0),
            Self::LinearBurn => (under + over - 1.0).max(0.0),
            Self::SoftLight => (1.0 - 2.0 * over) * under * under + 2.0 * over * under,
            Self::Difference => (under - over).abs(),
        }
    }
}

impl Layer {
    /// What it looks like by itself, whether it is shown or not; what is hidden
    /// in it stays out. `None` when there is nothing to see.
    pub fn draw(&self) -> Option<Piece> {
        let mut drawn = match &self.folder {
            Some(layers) => draw(layers)?,
            None => self.picture.clone()?,
        };
        for (x, y, pixel) in drawn.pixels.enumerate_pixels_mut() {
            let part = self.part(drawn.at.left + x as i32, drawn.at.top + y as i32);
            pixel.0[3] = (f32::from(pixel.0[3]) * part).round() as u8;
        }
        drawn.trimmed()
    }

    /// Whether it blends with more than the layers it is drawn with: with what
    /// lies under the lowest of them, which may be itself.
    pub fn blends_beyond(&self, lowest: bool) -> bool {
        match (&self.folder, self.blend) {
            // It blends with the layer it is clipped to.
            _ if self.clipped => lowest,
            (Some(inside), Mode::Through) => {
                let mut inside = inside.iter().enumerate();
                inside.any(|(i, layer)| layer.visible && layer.blends_beyond(lowest && i == 0))
            }
            (_, mode) => !matches!(mode, Mode::Through | Mode::Normal),
        }
    }

    /// How opaque it is at a pixel.
    fn part(&self, x: i32, y: i32) -> f32 {
        let mask = self.mask.as_ref().map_or(1.0, |mask| {
            let value = mask.at.index(x, y).and_then(|i| mask.values.get(i));
            value.map_or(mask.outside, |value| f32::from(*value) / 255.0)
        });
        self.opacity * mask
    }
}

impl Piece {
    /// Without the empty edges; `None` when all of it is empty.
    pub fn trimmed(self) -> Option<Self> {
        let mut full = Rect {
            left: i32::MAX,
            top: i32::MAX,
            right: i32::MIN,
            bottom: i32::MIN,
        };
        for (x, y, pixel) in self.pixels.enumerate_pixels() {
            if pixel.0[3] > 0 {
                let (x, y) = (self.at.left + x as i32, self.at.top + y as i32);
                full.left = full.left.min(x);
                full.top = full.top.min(y);
                full.right = full.right.max(x + 1);
                full.bottom = full.bottom.max(y + 1);
            }
        }
        if full.left == i32::MAX {
            return None;
        }
        Some(if full == self.at {
            self
        } else {
            self.cut(full)
        })
    }

    /// The part of it at `at`, empty where it has nothing.
    #[must_use]
    pub fn cut(&self, at: Rect) -> Self {
        let mut pixels = RgbaImage::new(at.width(), at.height());
        let (x, y) = (self.at.left - at.left, self.at.top - at.top);
        image::imageops::replace(&mut pixels, &self.pixels, x.into(), y.into());
        Self { at, pixels }
    }
}

/// What layers look like together, from the bottom up. Hidden ones stay out.
pub fn draw(layers: &[Layer]) -> Option<Piece> {
    let mut at = Rect::default();
    for layer in shown(layers) {
        at = at.with(&reach(layer));
    }
    if at.is_empty() {
        return None;
    }
    let mut under = Under {
        at,
        pixels: vec![[0.0; 4]; at.width() as usize * at.height() as usize],
    };
    under.lay_all(layers, 1.0, &|_, _| 1.0);
    let pixels = under.pixels.iter().flat_map(|pixel| {
        let part = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        pixel.map(part)
    });
    let pixels = RgbaImage::from_raw(at.width(), at.height(), pixels.collect())?;
    Piece { at, pixels }.trimmed()
}

fn shown(layers: &[Layer]) -> impl Iterator<Item = &Layer> {
    layers.iter().filter(|layer| layer.visible)
}

/// Where a layer has pixels.
fn reach(layer: &Layer) -> Rect {
    match &layer.folder {
        Some(layers) => shown(layers).fold(Rect::default(), |all, layer| all.with(&reach(layer))),
        None => layer
            .picture
            .as_ref()
            .map(|piece| piece.at)
            .unwrap_or_default(),
    }
}

/// What is drawn so far: colors from 0 to 1, without alpha in them.
struct Under {
    at: Rect,
    pixels: Vec<[f32; 4]>,
}

impl Under {
    fn lay_all(&mut self, layers: &[Layer], opacity: f32, part: &dyn Fn(i32, i32) -> f32) {
        let mut next = 0;
        while let Some(layer) = layers.get(next) {
            let clipped = layers[next + 1..].iter();
            let clipped = clipped.take_while(|layer| layer.clipped).count();
            let clipped = &layers[next + 1..next + 1 + clipped];
            next += 1 + clipped.len();
            if !layer.visible {
                // What is clipped to it goes with it.
                continue;
            }
            let part = |x: i32, y: i32| part(x, y) * layer.part(x, y) * opacity;
            if let (Some(inner), Mode::Through, []) = (&layer.folder, layer.blend, clipped) {
                self.lay_all(inner, 1.0, &part);
                continue;
            }
            let own = match &layer.folder {
                Some(inner) => draw(inner),
                None => layer.picture.clone(),
            };
            let Some(mut own) = own else { continue };
            if shown(clipped).next().is_some() {
                own = clip(own, clipped);
            }
            self.lay(&own, layer.blend, &part);
        }
    }

    fn lay(&mut self, piece: &Piece, mode: Mode, part: &dyn Fn(i32, i32) -> f32) {
        for (x, y, pixel) in piece.pixels.enumerate_pixels() {
            if pixel.0[3] == 0 {
                continue;
            }
            let (x, y) = (piece.at.left + x as i32, piece.at.top + y as i32);
            let Some(under) = self.at.index(x, y).map(|i| &mut self.pixels[i]) else {
                continue;
            };
            let [r, g, b, a] = pixel.0.map(|part| f32::from(part) / 255.0);
            *under = over(*under, [r, g, b, a * part(x, y)], mode);
        }
    }
}

/// `layers` over `base`, where `base` has pixels.
fn clip(base: Piece, layers: &[Layer]) -> Piece {
    let to_part = |part: &u8| f32::from(*part) / 255.0;
    let full = base.pixels.pixels().map(|pixel| {
        let [r, g, b, _] = pixel.0.each_ref().map(to_part);
        [r, g, b, 1.0]
    });
    let mut under = Under {
        at: base.at,
        pixels: full.collect(),
    };
    for layer in shown(layers) {
        let own = match &layer.folder {
            Some(inner) => draw(inner),
            None => layer.picture.clone(),
        };
        if let Some(own) = own {
            under.lay(&own, layer.blend, &|x, y| layer.part(x, y));
        }
    }
    let mut base = base;
    for (pixel, color) in base.pixels.pixels_mut().zip(&under.pixels) {
        let [r, g, b, _] = color.map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        *pixel = Rgba([r, g, b, pixel.0[3]]);
    }
    base
}

fn over(under: [f32; 4], [r, g, b, a]: [f32; 4], mode: Mode) -> [f32; 4] {
    let whole = a + under[3] * (1.0 - a);
    if whole <= 0.0 {
        return under;
    }
    let part = |below: f32, above: f32| {
        let mixed = (1.0 - under[3]) * above + under[3] * mode.mix(below, above);
        (a * mixed + (1.0 - a) * under[3] * below) / whole
    };
    [
        part(under[0], r),
        part(under[1], g),
        part(under[2], b),
        whole,
    ]
}

/// The bytes of a file, read from the front.
struct Bytes<'a> {
    left: &'a [u8],
    /// Whether lengths are of the kind for large files.
    large: bool,
}

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> anyhow::Result<&'a [u8]> {
        let (taken, left) = self
            .left
            .split_at_checked(count)
            .context("the file ends too early")?;
        self.left = left;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> anyhow::Result<[u8; N]> {
        Ok(self.take(N)?.try_into()?)
    }

    fn u8(&mut self) -> anyhow::Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn u16(&mut self) -> anyhow::Result<u16> {
        self.array().map(u16::from_be_bytes)
    }

    fn u32(&mut self) -> anyhow::Result<u32> {
        self.array().map(u32::from_be_bytes)
    }

    fn i32(&mut self) -> anyhow::Result<i32> {
        self.array().map(i32::from_be_bytes)
    }

    /// A length that has 8 bytes in a large file.
    fn length(&mut self, large: bool) -> anyhow::Result<usize> {
        let length = match large && self.large {
            true => self.array().map(u64::from_be_bytes)?,
            false => self.u32()?.into(),
        };
        Ok(usize::try_from(length)?)
    }

    /// The next part, with its length before it.
    fn part(&mut self, large: bool) -> anyhow::Result<Bytes<'a>> {
        let length = self.length(large)?;
        Ok(Bytes {
            left: self.take(length)?,
            large: self.large,
        })
    }

    fn rect(&mut self) -> anyhow::Result<Rect> {
        let (top, left) = (self.i32()?, self.i32()?);
        let (bottom, right) = (self.i32()?, self.i32()?);
        let at = Rect {
            left,
            top,
            right,
            bottom,
        };
        if at.width() > LONGEST || at.height() > LONGEST {
            bail!("a layer is larger than {LONGEST} pixels");
        }
        Ok(at)
    }

    /// A block with a name: its key and what is in it. `None` past the last.
    fn block(&mut self) -> anyhow::Result<Option<([u8; 4], Bytes<'a>)>> {
        if self.left.len() < 12 {
            return Ok(None);
        }
        let signature: [u8; 4] = self.array()?;
        if !matches!(&signature, b"8BIM" | b"8B64") {
            return Ok(None);
        }
        let key: [u8; 4] = self.array()?;
        let long = matches!(
            &key,
            b"LMsk"
                | b"Lr16"
                | b"Lr32"
                | b"Layr"
                | b"Mt16"
                | b"Mt32"
                | b"Mtrn"
                | b"Alph"
                | b"FMsk"
                | b"lnk2"
                | b"FEid"
                | b"FXid"
                | b"PxSD"
        );
        Ok(Some((key, self.part(long)?)))
    }
}

/// How the pixels of a file are stored.
#[derive(Clone, Copy)]
struct Kind {
    /// Bytes for each part of a color.
    depth: usize,
    gray: bool,
}

/// What a file says about a layer before the pixels of all.
struct Record {
    layer: Layer,
    at: Rect,
    mask: Option<(Rect, f32)>,
    channels: Vec<(i16, usize)>,
    folder: Folder,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Folder {
    No,
    /// It is the folder of those before it.
    Head,
    /// Those after it are in a folder.
    Foot,
}

/// Reads a file.
pub fn read(bytes: &[u8]) -> anyhow::Result<Psd> {
    let mut file = Bytes {
        left: bytes,
        large: false,
    };
    if file.array::<4>().ok().as_ref() != Some(b"8BPS") {
        bail!("this is no PSD file");
    }
    file.large = match file.u16()? {
        1 => false,
        2 => true,
        version => bail!("this is a PSD file of the unknown version {version}"),
    };
    file.take(8)?;
    let (height, width) = (file.u32()?, file.u32()?);
    if width.max(height) > LONGEST {
        bail!("the picture is larger than {LONGEST} pixels");
    }
    let depth = match file.u16()? {
        8 => 1,
        16 => 2,
        bits => bail!("its colors have {bits} bits: save it with 8 or 16 bits for each channel"),
    };
    let gray = match file.u16()? {
        1 => true,
        3 => false,
        _ => bail!("its colors are not RGB: save it as RGB"),
    };
    let kind = Kind { depth, gray };
    // The palette and what is said about the file.
    file.part(false)?;
    file.part(false)?;
    let mut all = file.part(true)?;
    let mut info = all.part(true)?;
    let mut layers = match info.left.is_empty() {
        true => Vec::new(),
        false => read_layers(&mut info, kind)?,
    };
    if layers.is_empty() && !all.left.is_empty() {
        // With 16 bits they are in a block further on.
        all.part(false)?;
        while let Some((key, mut block)) = all.block()? {
            let read = block.left.len();
            if matches!(&key, b"Lr16" | b"Layr") {
                layers = read_layers(&mut block, kind)?;
            }
            let spare = (4 - read % 4) % 4;
            all.take(spare.min(all.left.len()))?;
        }
    }
    Ok(Psd {
        width,
        height,
        layers,
    })
}

fn read_layers(from: &mut Bytes<'_>, kind: Kind) -> anyhow::Result<Vec<Layer>> {
    // Below 0 when the file has a picture of all of them with alpha.
    let count = i16::from_be_bytes(from.array()?).unsigned_abs();
    let records: anyhow::Result<Vec<_>> = (0..count).map(|_| record(from)).collect();
    // Folders are open from their foot to their head.
    let mut open: Vec<Vec<Layer>> = vec![Vec::new()];
    for record in records? {
        let Record {
            mut layer, folder, ..
        } = pixels(record, from, kind)?;
        match folder {
            Folder::Foot => {
                if open.len() > DEEPEST {
                    bail!("its folders are more than {DEEPEST} deep in one another");
                }
                open.push(Vec::new());
                continue;
            }
            Folder::Head => {
                let inside = match open.len() {
                    1 => bail!("one of its folders has no beginning"),
                    _ => open.pop().unwrap_or_default(),
                };
                layer.folder = Some(inside);
                layer.picture = None;
            }
            Folder::No => {}
        }
        if let Some(around) = open.last_mut() {
            around.push(layer);
        }
    }
    Ok(open.into_iter().flatten().collect())
}

fn record(from: &mut Bytes<'_>) -> anyhow::Result<Record> {
    let at = from.rect()?;
    let count = from.u16()?;
    let mut channels = Vec::new();
    for _ in 0..count {
        let id = i16::from_be_bytes(from.array()?);
        channels.push((id, from.length(true)?));
    }
    from.take(4)?;
    let blend: [u8; 4] = from.array()?;
    let (opacity, clipped, flags) = (from.u8()?, from.u8()?, from.u8()?);
    from.take(1)?;
    let mut more = from.part(false)?;
    let mut about = more.part(false)?;
    let mask = match about.left.len() >= 18 {
        true => {
            let at = about.rect()?;
            let outside = f32::from(about.u8()?) / 255.0;
            // The second bit switches it off.
            (about.u8()? & 2 == 0).then_some((at, outside))
        }
        false => None,
    };
    more.part(false)?;
    // The old name, in letters nobody knows the language of.
    let length = usize::from(more.u8()?);
    let mut name = String::from_utf8_lossy(more.take(length)?).into_owned();
    more.take(((4 - (length + 1) % 4) % 4).min(more.left.len()))?;
    let mut folder = Folder::No;
    let mut lacks = None;
    while let Some((key, mut block)) = more.block()? {
        match &key {
            b"luni" => {
                let count = block.u32()? as usize;
                let units = block.left.as_chunks().0.iter().take(count);
                let units: Vec<_> = units.copied().map(u16::from_be_bytes).collect();
                name = String::from_utf16_lossy(&units);
            }
            b"lsct" | b"lsdk" => {
                folder = match block.u32()? {
                    1 | 2 => Folder::Head,
                    3 => Folder::Foot,
                    _ => Folder::No,
                };
            }
            b"levl" | b"curv" | b"hue " | b"hue2" | b"blnc" | b"brit" | b"CgEd" | b"mixr"
            | b"clrL" | b"nvrt" | b"post" | b"thrs" | b"grdm" | b"selc" | b"phfl" | b"vibA"
            | b"blwh" | b"expA" => lacks = Some("an adjustment"),
            b"lfx2" | b"lmfx" => lacks = lacks.or(Some("an effect")),
            _ => {}
        }
    }
    let mode = Mode::of(&blend);
    if mode.is_none() && folder != Folder::Foot {
        lacks = lacks.or(Some("a way of blending"));
    }
    let layer = Layer {
        name: name.trim_end_matches('\0').trim().to_owned(),
        visible: flags & 2 == 0,
        lacks,
        folder: None,
        opacity: f32::from(opacity) / 255.0,
        clipped: clipped != 0,
        blend: mode.unwrap_or(Mode::Normal),
        mask: None,
        picture: None,
    };
    Ok(Record {
        layer,
        at,
        mask,
        channels,
        folder,
    })
}

/// Reads the pixels of the layer `record` is about.
fn pixels(mut record: Record, from: &mut Bytes<'_>, kind: Kind) -> anyhow::Result<Record> {
    let at = record.at;
    let (width, height) = (at.width() as usize, at.height() as usize);
    let mut rgba = match record.folder == Folder::No && !at.is_empty() {
        true => vec![255_u8; width * height * 4],
        false => Vec::new(),
    };
    for (id, length) in std::mem::take(&mut record.channels) {
        let mut data = Bytes {
            left: from.take(length)?,
            large: from.large,
        };
        let places: &[usize] = match id {
            0 if kind.gray => &[0, 1, 2],
            0 => &[0],
            1 if !kind.gray => &[1],
            2 if !kind.gray => &[2],
            -1 => &[3],
            -2 => {
                if let Some((at, outside)) = record.mask {
                    let values = channel(&mut data, at, kind.depth)?;
                    record.layer.mask = Some(Mask {
                        at,
                        outside,
                        values,
                    });
                }
                continue;
            }
            _ => continue,
        };
        if rgba.is_empty() {
            continue;
        }
        let values = channel(&mut data, at, kind.depth)?;
        for (pixel, value) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(values) {
            for place in places {
                pixel[*place] = value;
            }
        }
    }
    if let Some(pixels) = RgbaImage::from_raw(at.width(), at.height(), rgba) {
        let piece = (!at.is_empty()).then_some(Piece { at, pixels });
        record.layer.picture = piece;
    }
    Ok(record)
}

/// The values of one channel, a byte each.
fn channel(from: &mut Bytes<'_>, at: Rect, depth: usize) -> anyhow::Result<Vec<u8>> {
    let (width, height) = (at.width() as usize, at.height() as usize);
    if width == 0 || height == 0 || from.left.len() < 2 {
        return Ok(vec![0; width * height]);
    }
    let row = width * depth;
    let mut raw = match from.u16()? {
        0 => from.left.to_vec(),
        1 => {
            let mut lengths = Vec::with_capacity(height);
            for _ in 0..height {
                lengths.push(match from.large {
                    true => from.u32()? as usize,
                    false => from.u16()?.into(),
                });
            }
            let mut raw = Vec::with_capacity(row * height);
            for (i, length) in lengths.into_iter().enumerate() {
                unpack(from.take(length)?, &mut raw);
                raw.resize(row * (i + 1), 0);
            }
            raw
        }
        way @ (2 | 3) => {
            let mut raw = Vec::with_capacity(row * height);
            let unzip = flate2::read::ZlibDecoder::new(from.left);
            unzip
                .take((row * height) as u64)
                .read_to_end(&mut raw)
                .context("its pixels are damaged")?;
            if way == 3 {
                raw.chunks_mut(row).for_each(|row| add_up(row, depth));
            }
            raw
        }
        way => bail!("its pixels are stored in the unknown way {way}"),
    };
    raw.resize(row * height, 0);
    Ok(match depth {
        1 => raw,
        // The first byte is the larger part.
        _ => raw.chunks_exact(depth).map(|value| value[0]).collect(),
    })
}

/// Pixels that follow one another: as many as it says, or one repeated.
fn unpack(mut packed: &[u8], raw: &mut Vec<u8>) {
    while let Some((head, rest)) = packed.split_first() {
        let head = i32::from(*head as i8);
        packed = rest;
        if head >= 0 {
            let count = (head as usize + 1).min(packed.len());
            raw.extend_from_slice(&packed[..count]);
            packed = &packed[count..];
        } else if head != -128
            && let Some((value, rest)) = packed.split_first()
        {
            raw.extend(std::iter::repeat_n(*value, (1 - head) as usize));
            packed = rest;
        }
    }
}

/// Undoes a row that only has what is different from the pixel before.
fn add_up(row: &mut [u8], depth: usize) {
    if depth == 1 {
        for i in 1..row.len() {
            row[i] = row[i].wrapping_add(row[i - 1]);
        }
        return;
    }
    let mut before = 0_u16;
    for value in row.as_chunks_mut().0 {
        before = before.wrapping_add(u16::from_be_bytes(*value));
        *value = before.to_be_bytes();
    }
}

/// Writing files for tests, in the ways programs write them.
#[cfg(test)]
pub(crate) mod sample {
    use std::io::Write as _;

    /// A layer of one color, or a folder.
    pub(crate) struct Layer {
        pub(crate) name: &'static str,
        pub(crate) hidden: bool,
        pub(crate) kind: Kind,
        pub(crate) blend: &'static [u8; 4],
        pub(crate) clipped: bool,
        pub(crate) opacity: u8,
    }

    pub(crate) enum Kind {
        /// Its left, top, width and height, and its color.
        Paint([i32; 4], [u8; 4]),
        Folder(Vec<Layer>),
    }

    pub(crate) fn paint(name: &'static str, at: [i32; 4], color: [u8; 4]) -> Layer {
        Layer {
            name,
            hidden: false,
            kind: Kind::Paint(at, color),
            blend: b"norm",
            clipped: false,
            opacity: 255,
        }
    }

    /// `layers` from the bottom up.
    pub(crate) fn folder(name: &'static str, layers: Vec<Layer>) -> Layer {
        Layer {
            kind: Kind::Folder(layers),
            blend: b"pass",
            ..paint(name, [0; 4], [0; 4])
        }
    }

    pub(crate) fn hidden(layer: Layer) -> Layer {
        Layer {
            hidden: true,
            ..layer
        }
    }

    /// How the pixels are stored: 0 plain, 1 packed, 2 and 3 zipped.
    pub(crate) fn file(size: (u32, u32), layers: &[Layer], way: u16) -> Vec<u8> {
        let (mut records, mut pixels) = (Vec::new(), Vec::new());
        let mut count = 0_i16;
        for layer in layers {
            put(layer, way, &mut records, &mut pixels, &mut count);
        }
        let mut info = count.to_be_bytes().to_vec();
        info.extend(records);
        info.extend(pixels);
        info.resize(info.len().next_multiple_of(2), 0);
        let mut section = part(&info);
        section.extend(0_u32.to_be_bytes());

        let mut file = b"8BPS\0\x01\0\0\0\0\0\0\0\x04".to_vec();
        file.extend(size.1.to_be_bytes());
        file.extend(size.0.to_be_bytes());
        file.extend(b"\0\x08\0\x03\0\0\0\0\0\0\0\0");
        file.extend(part(&section));
        file.extend(b"\0\0");
        file
    }

    fn part(bytes: &[u8]) -> Vec<u8> {
        let mut part = (bytes.len() as u32).to_be_bytes().to_vec();
        part.extend(bytes);
        part
    }

    fn put(layer: &Layer, way: u16, records: &mut Vec<u8>, pixels: &mut Vec<u8>, count: &mut i16) {
        if let Kind::Folder(inside) = &layer.kind {
            let foot = paint("</Layer group>", [0; 4], [0; 4]);
            record(&foot, Some(3), [0; 4], &[], records);
            *count += 1;
            for layer in inside {
                put(layer, way, records, pixels, count);
            }
            record(layer, Some(1), [0; 4], &[], records);
            *count += 1;
            return;
        }
        let Kind::Paint([left, top, width, height], color) = layer.kind else {
            return;
        };
        let (wide, high) = (width as usize, height as usize);
        let mut channels = Vec::new();
        for (id, value) in [
            (-1_i16, color[3]),
            (0, color[0]),
            (1, color[1]),
            (2, color[2]),
        ] {
            let mut data = way.to_be_bytes().to_vec();
            let row = vec![value; wide];
            match way {
                0 => data.extend(row.repeat(high)),
                1 => {
                    let mut packed = Vec::new();
                    for part in row.chunks(128) {
                        packed.push((1 - part.len() as i32) as i8 as u8);
                        packed.push(value);
                    }
                    for _ in 0..high {
                        data.extend((packed.len() as u16).to_be_bytes());
                    }
                    data.extend(packed.repeat(high));
                }
                _ => {
                    let mut row = row;
                    if way == 3 {
                        // Only what is different from the one before.
                        row[1..].fill(0);
                    }
                    let level = flate2::Compression::fast();
                    let mut zip = flate2::write::ZlibEncoder::new(Vec::new(), level);
                    zip.write_all(&row.repeat(high)).expect("zipped");
                    data.extend(zip.finish().expect("zipped"));
                }
            }
            channels.push((id, data.len()));
            pixels.extend(data);
        }
        let at = [top, left, top + height, left + width];
        record(layer, None, at, &channels, records);
        *count += 1;
    }

    fn record(
        layer: &Layer,
        folder: Option<u32>,
        at: [i32; 4],
        channels: &[(i16, usize)],
        to: &mut Vec<u8>,
    ) {
        to.extend(at.into_iter().flat_map(i32::to_be_bytes));
        to.extend((channels.len() as u16).to_be_bytes());
        for (id, length) in channels {
            to.extend(id.to_be_bytes());
            to.extend((*length as u32).to_be_bytes());
        }
        to.extend(b"8BIM");
        to.extend(layer.blend);
        let flags = u8::from(layer.hidden) << 1;
        to.extend([layer.opacity, layer.clipped.into(), flags, 0]);
        let mut more = vec![0; 8];
        // An old name that nobody can read, and the real one after it.
        more.extend(b"\x03???");
        let units: Vec<_> = layer.name.encode_utf16().collect();
        let mut name = (units.len() as u32).to_be_bytes().to_vec();
        name.extend(units.iter().flat_map(|unit| unit.to_be_bytes()));
        name.resize(name.len().next_multiple_of(4), 0);
        more.extend(b"8BIMluni");
        more.extend(part(&name));
        if let Some(folder) = folder {
            more.extend(b"8BIMlsct");
            more.extend(part(&folder.to_be_bytes()));
        }
        to.extend(part(&more));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        draw, read,
        sample::{Layer, file, folder, hidden, paint},
    };

    const RED: [u8; 4] = [255, 0, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];

    #[test]
    fn every_way_of_storing_pixels_is_read() {
        let layers = [
            paint("body", [2, 1, 200, 3], RED),
            folder(
                "顔",
                vec![hidden(paint("笑顔", [4, 1, 2, 2], [10, 200, 30, 128]))],
            ),
        ];
        for way in 0..=3 {
            let psd = read(&file((210, 6), &layers, way)).expect("a file");
            assert_eq!((psd.width, psd.height, psd.layers.len()), (210, 6, 2));
            let body = psd.layers[0].draw().expect("a picture");
            assert_eq!((body.at.left, body.at.top, body.at.width()), (2, 1, 200));
            assert!(body.pixels.pixels().all(|pixel| pixel.0 == RED), "{way}");
            let faces = psd.layers[1].folder.as_ref().expect("a folder");
            assert_eq!(
                (psd.layers[1].name.as_str(), &*faces[0].name),
                ("顔", "笑顔")
            );
            assert!(!faces[0].visible);
            let smile = faces[0].draw().expect("a picture");
            assert_eq!(smile.pixels.get_pixel(1, 1).0, [10, 200, 30, 128], "{way}");
            assert!(psd.layers[1].draw().is_none(), "all of it is hidden");
        }
    }

    #[test]
    fn layers_lie_over_each_other() {
        let half = Layer {
            opacity: 128,
            ..paint("shade", [0, 0, 4, 2], [0, 0, 0, 255])
        };
        let multiplied = Layer {
            blend: b"mul ",
            clipped: true,
            ..paint("light", [0, 0, 9, 9], [128, 255, 255, 255])
        };
        let layers = [paint("body", [1, 0, 2, 2], RED), multiplied, half];
        let psd = read(&file((4, 2), &layers, 1)).expect("a file");
        let whole = draw(&psd.layers).expect("a picture");
        assert_eq!((whole.at.width(), whole.at.height()), (4, 2));
        // The one that is clipped has no pixels beside the body.
        assert_eq!(whole.pixels.get_pixel(0, 0).0, [0, 0, 0, 128]);
        assert_eq!(whole.pixels.get_pixel(1, 0).0, [64, 0, 0, 255]);
        let light = &psd.layers[1];
        assert!(light.blends_beyond(true) && !light.blends_beyond(false));
        let blue = [paint("a", [0, 0, 1, 1], BLUE)];
        let psd = read(&file((4, 2), &blue, 1)).expect("a file");
        assert_eq!(draw(&psd.layers).expect("a picture").at.width(), 1);
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let whole = file((8, 8), &[paint("a", [0, 0, 8, 8], RED)], 1);
        for length in 0..whole.len() - 4 {
            // It may be read as far as it goes, and must not panic.
            let _ = read(&whole[..length]);
        }
        assert!(read(b"GIF89a").is_err());
        assert!(read(&whole[..60]).is_err());
        let mut large = whole.clone();
        large[14..18].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(read(&large).is_err());
    }
}
