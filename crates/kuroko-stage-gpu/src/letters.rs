//! Writes on cards with the fonts of the system.

use std::sync::{Mutex, OnceLock, PoisonError};

use cosmic_text::{
    Align, Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping,
    SwashCache, Weight,
};
use nsh_core::Rgba;
use tiny_skia::Pixmap;

use crate::card::{LINE, Words};

/// The system's fonts. Reading them all takes a moment, so they are read once,
/// and only when there is a card to write.
struct Pen {
    fonts: FontSystem,
    glyphs: SwashCache,
}

fn pen() -> &'static Mutex<Pen> {
    static PEN: OnceLock<Mutex<Pen>> = OnceLock::new();
    PEN.get_or_init(|| {
        let mut fonts = FontSystem::new();
        // What NSH writes with where a theme names no font.
        if cfg!(windows) {
            fonts.db_mut().set_sans_serif_family("Segoe UI");
        } else if cfg!(target_os = "macos") {
            fonts.db_mut().set_sans_serif_family("Helvetica Neue");
        }
        Mutex::new(Pen {
            fonts,
            glyphs: SwashCache::new(),
        })
    })
}

impl Pen {
    fn lay_out(&mut self, words: &Words, text: &str, width: f32) -> Buffer {
        let metrics = Metrics::new(words.size.max(1.0), words.size.max(1.0) * LINE);
        let mut buffer = Buffer::new(&mut self.fonts, metrics);
        buffer.set_size(Some(width.max(1.0)), None);
        if words.lines != usize::MAX {
            let limit = EllipsizeHeightLimit::Lines(words.lines);
            buffer.set_ellipsize(Ellipsize::End(limit));
        }
        let attrs = Attrs::new()
            .family(Family::SansSerif)
            .weight(Weight(words.weight));
        let align = words.centered.then_some(Align::Center);
        buffer.set_text(text, &attrs, Shaping::Advanced, align);
        buffer.shape_until_scroll(&mut self.fonts, false);
        buffer
    }
}

/// How long and high `text` is in lines of at most `width`.
pub(crate) fn measure(words: &Words, text: &str, width: f32) -> (f32, f32) {
    let mut pen = pen().lock().unwrap_or_else(PoisonError::into_inner);
    extent(&pen.lay_out(words, text, width))
}

/// Writes `text` with its upper left corner at `x`, `y`, broken into lines of
/// at most `width`, and returns its height.
pub(crate) fn write(
    pixels: &mut Pixmap,
    words: &Words,
    text: &str,
    (x, y): (f32, f32),
    width: f32,
) -> f32 {
    let mut pen = pen().lock().unwrap_or_else(PoisonError::into_inner);
    let mut buffer = pen.lay_out(words, text, width);
    let (_, high) = extent(&buffer);
    let Pen { fonts, glyphs } = &mut *pen;
    let part = |value: f32| (value * 255.0).round() as u8;
    let Rgba { r, g, b, a } = words.color;
    let ink = cosmic_text::Color::rgba(part(r), part(g), part(b), part(a));
    let (columns, rows) = (pixels.width() as i32, pixels.height() as i32);
    let (left, top) = (x.round() as i32, y.round() as i32);
    let pixels = pixels.data_mut();
    buffer.draw(fonts, glyphs, ink, |x, y, width, height, color| {
        for (dx, dy) in (0..height as i32).flat_map(|dy| (0..width as i32).map(move |dx| (dx, dy)))
        {
            let (x, y) = (left + x + dx, top + y + dy);
            if (0..columns).contains(&x) && (0..rows).contains(&y) {
                let at = (y * columns + x) as usize * 4;
                let over = [color.r(), color.g(), color.b(), 255];
                crate::card::lay(&mut pixels[at..at + 4], over, u32::from(color.a()));
            }
        }
    });
    high
}

fn extent(buffer: &Buffer) -> (f32, f32) {
    buffer.layout_runs().fold((0.0, 0.0), |(long, high), run| {
        (f32::max(long, run.line_w), high + run.line_height)
    })
}
