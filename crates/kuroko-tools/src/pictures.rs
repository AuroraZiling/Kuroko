//! Smaller files for the pictures of an export.

use std::io::Cursor;

use image::{
    ColorType, DynamicImage, ImageBuffer, ImageDecoder as _, ImageFormat, ImageReader, Rgba,
    Rgba32FImage,
    codecs::{jpeg::JpegEncoder, png},
    imageops::FilterType,
    metadata::Orientation,
};
use webp::{Encoder, WebPConfig};

/// A picture that shows no more on a screen of this size is as good as one
/// that shows more.
const SCREEN: (u32, u32) = (3840, 2160);
/// The quality of a JPEG that is made smaller.
const JPEG_QUALITY: u8 = 90;

/// How large the pictures of a kind have to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Room {
    /// They fill the stage.
    Stage(u32, u32),
    /// They stand on the stage, no higher than it.
    Height(u32),
    /// Their size counts, as where a theme names edges in pixels.
    AsIs,
}

impl Room {
    /// What fills a stage of this size: twice the stage, or a screen where
    /// that is more.
    pub(crate) fn of_stage(width: u32, height: u32) -> Self {
        let sides = f64::from(width) / f64::from(height);
        let (width, height) = (f64::from(width) * 2.0, f64::from(height) * 2.0);
        let screen = f64::from(SCREEN.1).max(f64::from(SCREEN.0) / sides);
        let grown = (screen / height).max(1.0);
        Self::Stage(
            (width * grown).round() as u32,
            (height * grown).round() as u32,
        )
    }

    /// The size a picture of `width` × `height` pixels gets, if it is larger
    /// than it has to be.
    fn fit(self, width: u32, height: u32) -> Option<(u32, u32)> {
        let (wide, high) = (f64::from(width), f64::from(height));
        let scale = match self {
            Self::Stage(w, h) => (f64::from(w) / wide).max(f64::from(h) / high),
            Self::Height(h) => f64::from(h) / high,
            Self::AsIs => return None,
        };
        let sized = |side: f64| (side * scale).round().max(1.0) as u32;
        (scale < 1.0).then(|| (sized(wide), sized(high)))
    }
}

/// A smaller file for the picture `bytes`, and the format it has, or `None`
/// where there is none: the picture is not larger than it has to be, and `webp`
/// has nothing to gain. What cannot be read stays as it is, too: whoever plays
/// the game sees what the author sees. So does a picture that moves, of which
/// only the first frame would be left.
pub(crate) fn smaller(bytes: &[u8], room: Room, webp: bool) -> Option<(Vec<u8>, &'static str)> {
    if moves(bytes) {
        return None;
    }
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format();
    let reader = reader.ok()?;
    let format = reader.format()?;
    let mut decoder = reader.into_decoder().ok()?;
    let (width, height) = decoder.dimensions();
    let size = room.fit(width, height);
    let webp = webp && format == ImageFormat::Png;
    if size.is_none() && !webp {
        return None;
    }
    // What a new file would not say: how the picture is turned, or that its
    // colors are others than the usual ones, or finer.
    let plain = matches!(
        decoder.color_type(),
        ColorType::L8 | ColorType::La8 | ColorType::Rgb8 | ColorType::Rgba8
    );
    let turned = decoder.orientation().ok()? != Orientation::NoTransforms;
    let profile = decoder.icc_profile().ok()?;
    if !plain || turned || profile.is_some_and(|profile| !is_srgb(&profile)) {
        return None;
    }
    let picture = DynamicImage::from_decoder(decoder).ok()?;
    let picture = match size {
        Some((width, height)) => scaled(picture, width, height),
        None => picture,
    };
    let made = match format {
        ImageFormat::Jpeg => (jpeg(&picture)?, "jpg"),
        ImageFormat::Png if !webp => (png(&picture)?, "png"),
        _ => (lossless(&picture)?, "webp"),
    };
    (made.0.len() < bytes.len()).then_some(made)
}

/// Whether a PNG or a WebP has more than one frame. Both say so before the
/// first of them.
fn moves(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(4096)];
    let has = |name: &[u8]| head.windows(name.len()).any(|part| part == name);
    let png = bytes.starts_with(b"\x89PNG") && has(b"acTL");
    let webp = bytes.starts_with(b"RIFF") && head.get(8..12) == Some(b"WEBP") && has(b"ANIM");
    png || webp
}

/// Whether a color profile is the one everybody assumes.
fn is_srgb(profile: &[u8]) -> bool {
    let named = |name: &[u8]| profile.windows(name.len()).any(|part| part == name);
    // Newer profiles have their name in UTF-16.
    named(b"sRGB") || named(b"s\0R\0G\0B")
}

/// The picture in another size. Its colors are weighted with its alpha, or
/// clear pixels would show at the edges.
fn scaled(picture: DynamicImage, width: u32, height: u32) -> DynamicImage {
    const FILTER: FilterType = FilterType::Lanczos3;

    if !picture.color().has_alpha() {
        return picture.resize_exact(width, height, FILTER);
    }
    let straight = picture.into_rgba8();
    let weighted: Rgba32FImage =
        ImageBuffer::from_fn(straight.width(), straight.height(), |x, y| {
            let Rgba([r, g, b, a]) = *straight.get_pixel(x, y);
            let alpha = f32::from(a) / 255.0;
            let [r, g, b] = [r, g, b].map(|c| f32::from(c) / 255.0 * alpha);
            Rgba([r, g, b, alpha])
        });
    let small = image::imageops::resize(&weighted, width, height, FILTER);
    let small = ImageBuffer::from_fn(width, height, |x, y| {
        let Rgba([r, g, b, alpha]) = *small.get_pixel(x, y);
        let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let straight = |c: f32| if alpha > 0.0 { byte(c / alpha) } else { 0 };
        Rgba([straight(r), straight(g), straight(b), byte(alpha)])
    });
    DynamicImage::ImageRgba8(small)
}

fn jpeg(picture: &DynamicImage) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
    picture.write_with_encoder(encoder).ok()?;
    Some(bytes)
}

fn png(picture: &DynamicImage) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let (compression, filter) = (png::CompressionType::Best, png::FilterType::Adaptive);
    let encoder = png::PngEncoder::new_with_quality(&mut bytes, compression, filter);
    picture.write_with_encoder(encoder).ok()?;
    Some(bytes)
}

/// The picture as WebP, pixel by pixel what it was, those that are clear
/// included.
fn lossless(picture: &DynamicImage) -> Option<Vec<u8>> {
    let mut config = WebPConfig::new().ok()?;
    config.lossless = 1;
    config.exact = 1;
    config.method = 4;
    config.quality = 75.0;
    let (width, height) = (picture.width(), picture.height());
    let encoded = if picture.color().has_alpha() {
        let pixels = picture.to_rgba8();
        Encoder::from_rgba(&pixels, width, height).encode_advanced(&config)
    } else {
        let pixels = picture.to_rgb8();
        Encoder::from_rgb(&pixels, width, height).encode_advanced(&config)
    };
    Some(encoded.ok()?.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture that no format makes much smaller, with clear and half clear
    /// pixels.
    fn picture(width: u32, height: u32) -> DynamicImage {
        DynamicImage::ImageRgba8(ImageBuffer::from_fn(width, height, |x, y| {
            let part = |by: u32| ((x * by + y * 7) % 256) as u8;
            let alpha = match x % 5 {
                0 => 0,
                1 => 128,
                _ => 255,
            };
            Rgba([part(3), part(5), part(11), alpha])
        }))
    }

    fn encoded(picture: &DynamicImage, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        picture.write_to(&mut bytes, format).expect("written");
        bytes.into_inner()
    }

    #[test]
    fn a_stage_has_room_for_a_large_screen() {
        assert_eq!(Room::of_stage(1920, 1080), Room::Stage(3840, 2160));
        assert_eq!(Room::of_stage(1280, 720), Room::Stage(3840, 2160));
        assert_eq!(Room::of_stage(2560, 1440), Room::Stage(5120, 2880));
        // A stage for a phone is as wide or as high as the screen at least.
        assert_eq!(Room::of_stage(1080, 1920), Room::Stage(3840, 6827));
    }

    #[test]
    fn webp_loses_nothing() {
        let picture = picture(64, 48);
        let png = encoded(&picture, ImageFormat::Png);
        let (webp, format) = smaller(&png, Room::AsIs, true).expect("it is smaller");
        assert_eq!(format, "webp");
        let read = image::load_from_memory(&webp).expect("a picture");
        assert_eq!(read.to_rgba8(), picture.to_rgba8());
        assert!(smaller(&png, Room::AsIs, false).is_none());
    }

    #[test]
    fn a_picture_that_moves_stays_as_it_is() {
        let png = encoded(&picture(400, 300), ImageFormat::Png);
        assert!(smaller(&png, Room::Height(30), true).is_some());
        // The chunk that says how many frames there are, after the header.
        let mut moving = png[..33].to_vec();
        moving.extend(b"\0\0\0\x08acTL\0\0\0\x02\0\0\0\0\xf3\x8d\x93\x70");
        moving.extend(&png[33..]);
        assert_eq!(smaller(&moving, Room::Height(30), true), None);
        let webp = b"RIFF\0\0\0\0WEBPVP8X\x0a\0\0\0\x02\0\0\0\0\0\0\0\0\0ANIM";
        assert!(moves(webp) && !moves(&png));
    }

    #[test]
    fn a_picture_shrinks_to_its_room() {
        let picture = picture(400, 300);
        let png = encoded(&picture, ImageFormat::Png);
        let size = |room, webp| {
            let (bytes, format) = smaller(&png, room, webp)?;
            let read = image::load_from_memory(&bytes).expect("a picture");
            Some((read.width(), read.height(), format))
        };
        // The longer way decides: it still covers the stage.
        assert_eq!(size(Room::Stage(100, 100), false), Some((133, 100, "png")));
        assert_eq!(size(Room::Height(30), true), Some((40, 30, "webp")));
        assert_eq!(size(Room::Stage(400, 20), false), None);

        let opaque = DynamicImage::ImageRgb8(picture.to_rgb8());
        let jpeg = encoded(&opaque, ImageFormat::Jpeg);
        let (small, format) = smaller(&jpeg, Room::Height(100), true).expect("smaller");
        assert_eq!(format, "jpg");
        let small = image::load_from_memory(&small).expect("a picture");
        assert_eq!((small.width(), small.height()), (133, 100));
        // JPEGs lost something already: another format would only be larger.
        assert!(smaller(&jpeg, Room::AsIs, true).is_none());
    }

    #[test]
    fn what_is_unusual_stays() {
        assert!(smaller(b"no picture", Room::Height(1), true).is_none());
        let fine = DynamicImage::ImageRgb16(picture(64, 48).to_rgb16());
        let fine = encoded(&fine, ImageFormat::Png);
        assert!(smaller(&fine, Room::Height(4), true).is_none());
        assert!(is_srgb(b"...sRGB IEC61966-2.1") && !is_srgb(b"Display P3"));
    }
}
