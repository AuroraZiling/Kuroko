//! What stands in for art that does not exist yet, as pictures: a storyboard,
//! readable at a glance. `src/stage/Placeholder.tsx` of the player's package
//! makes the same cards of views; every measure here is one of its measures.

use std::{
    str::FromStr,
    sync::{Mutex, OnceLock, PoisonError},
};

use cosmic_text::{
    Align, Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping,
    SwashCache, Weight,
};
use nsh_core::{Hsla, Rgba};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, PathBuilder, Pixmap,
    Point, Rect, SpreadMode, Stroke, Transform,
};

/// Width over height of a character without a picture.
pub(crate) const FIGURE_ASPECT: f32 = 0.52;

/// Width over height of a prop without a picture.
pub(crate) const THING_ASPECT: f32 = 1.0;

/// The color of words on the stage.
const INK: Rgba = Rgba {
    r: 245.0 / 255.0,
    g: 245.0 / 255.0,
    b: 247.0 / 255.0,
    a: 1.0,
};

/// A card to draw.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Card {
    /// A background, a CG or a video.
    Place {
        /// What kind of thing it is, in the player's language.
        kind: String,
        key: String,
        description: Option<String>,
    },
    /// A character.
    Figure {
        name: String,
        color: String,
        expression: String,
        note: Option<String>,
    },
    /// A prop.
    Thing { key: String, note: Option<String> },
}

impl Card {
    /// The card in `width` × `height` pixels.
    pub(crate) fn draw(&self, width: u32, height: u32) -> Pixmap {
        let size = (width.max(1), height.max(1));
        let mut sheet = Sheet {
            pixels: Pixmap::new(size.0, size.1).expect("a size above zero"),
        };
        match self {
            Card::Place {
                kind,
                key,
                description,
            } => place(&mut sheet, kind, key, description.as_deref()),
            Card::Figure {
                name,
                color,
                expression,
                note,
            } => figure(&mut sheet, name, color, expression, note.as_deref()),
            Card::Thing { key, note } => thing(&mut sheet, key, note.as_deref()),
        }
        sheet.pixels
    }
}

fn place(sheet: &mut Sheet, kind: &str, key: &str, description: Option<&str>) {
    let (width, height) = sheet.size();
    let unit = height / 100.0;
    let (top, bottom) = shades(key);
    // CSS `linear-gradient(170deg, …)`: nearly down, a little to the right.
    let (sin, cos) = 170_f32.to_radians().sin_cos();
    let reach = (width * sin).abs() / 2.0 + (height * cos).abs() / 2.0;
    let center = (width / 2.0, height / 2.0);
    let ends = (
        Point::from_xy(center.0 - sin * reach, center.1 + cos * reach),
        Point::from_xy(center.0 + sin * reach, center.1 - cos * reach),
    );
    let whole = PathBuilder::from_rect(rect(0.0, 0.0, width, height));
    sheet.fill(&whole, &gradient(ends, top, bottom));

    let line = (unit * 0.15).max(1.0);
    let inset = (unit * 5.0 + line / 2.0, unit * 4.0 + line / 2.0);
    let frame = PathBuilder::from_rect(rect(
        inset.0,
        inset.1,
        width - inset.0 * 2.0,
        height - inset.1 * 2.0,
    ));
    sheet.stroke(
        &frame,
        &solid(faded(INK, 0.25)),
        line,
        Transform::identity(),
    );

    // In the corner, as on a storyboard: characters stand in the middle.
    let (left, at) = (unit * 9.0, unit * 7.5);
    let widest = width * 0.3;
    let icon = unit * 2.6;
    picture_icon(sheet, left, at, icon);
    let small = Words {
        size: unit * 2.2,
        color: faded(INK, 0.7),
        ..Words::default()
    };
    let beside = icon + unit;
    let label = format!("{kind} · {key}");
    let label_height = sheet.write(&small, &label, left + beside, at, widest - beside);
    let words = Words {
        size: unit * 3.4,
        weight: 600,
        ..Words::default()
    };
    let below = at + label_height.max(icon) + unit * 0.8;
    sheet.write(&words, description.unwrap_or(key), left, below, widest);
}

fn figure(sheet: &mut Sheet, name: &str, color: &str, expression: &str, note: Option<&str>) {
    let (width, height) = sheet.size();
    let unit = height / 100.0;
    let color = Rgba::from_str(color).unwrap_or(Rgba {
        r: 0.58,
        g: 0.64,
        b: 0.72,
        a: 1.0,
    });
    let line = (unit * 0.3).max(1.0);
    let down = |from: f32, to: f32| (Point::from_xy(0.0, from), Point::from_xy(0.0, to));

    let head = unit * 21.0;
    let (middle, crown) = (width / 2.0, unit * 2.0);
    let round = ((head - line) / 2.0).max(0.01);
    let round = PathBuilder::from_circle(middle, crown + head / 2.0, round).expect("a circle");
    let shade = gradient(
        down(crown, crown + head),
        dark(color, 0.52),
        dark(color, 0.38),
    );
    sheet.fill(&round, &shade);
    sheet.stroke(&round, &solid(color), line, Transform::identity());

    // The shoulders, open at the lower edge.
    let top = crown + head + unit * 1.6;
    let body = shoulders(
        line / 2.0,
        top + line / 2.0,
        width - line,
        height,
        unit * 20.0,
    );
    let shade = gradient(down(top, height), dark(color, 0.27), dark(color, 0.1));
    sheet.fill(&body, &shade);
    sheet.stroke(&body, &solid(color), line, Transform::identity());

    let side = unit * 4.0 + line;
    let widest = width - side * 2.0;
    let mut at = top + line + unit * 9.0;
    let named = Words {
        size: unit * 4.0,
        weight: 700,
        centered: true,
        ..Words::default()
    };
    at += sheet.write(&named, name, side, at, widest) + unit * 1.4;
    let small = Words {
        size: unit * 2.4,
        centered: true,
        ..Words::default()
    };
    let (long, high) = sheet.measure(&small, expression, widest);
    let (pad_x, pad_y) = (unit * 2.0, unit * 0.6);
    let pill = rounded(
        middle - long / 2.0 - pad_x,
        at,
        long + pad_x * 2.0,
        high + pad_y * 2.0,
        unit * 2.0,
    );
    sheet.fill(&pill, &solid(faded(color, 0.35)));
    sheet.write(&small, expression, side, at + pad_y, widest);
    at += high + pad_y * 2.0 + unit * 1.4;
    if let Some(note) = note {
        let quiet = Words {
            size: unit * 2.2,
            color: faded(INK, 0.75),
            centered: true,
            lines: 4,
            ..Words::default()
        };
        sheet.write(&quiet, note, side, at, widest);
    }
}

fn thing(sheet: &mut Sheet, key: &str, note: Option<&str>) {
    let (width, height) = sheet.size();
    let unit = height / 100.0;
    let (top, bottom) = shades(key);
    let line = (unit * 0.8).max(1.0);
    let edge = line / 2.0;
    let frame = rounded(edge, edge, width - line, height - line, unit * 8.0 - edge);
    let ends = (Point::from_xy(0.0, 0.0), Point::from_xy(0.0, height));
    sheet.fill(&frame, &gradient(ends, top, bottom));
    sheet.stroke(
        &frame,
        &solid(faded(INK, 0.35)),
        line,
        Transform::identity(),
    );

    // The icon, the key and the note, in the middle of the box.
    let side = unit * 8.0 + line;
    let widest = width - side * 2.0;
    let (icon, gap) = (unit * 16.0, unit * 3.0);
    let named = Words {
        size: unit * 9.0,
        weight: 600,
        centered: true,
        lines: 2,
        ..Words::default()
    };
    let quiet = Words {
        size: unit * 6.5,
        color: faded(INK, 0.75),
        centered: true,
        lines: 3,
        ..Words::default()
    };
    let words = [Some((&named, key)), note.map(|note| (&quiet, note))];
    let words = words.into_iter().flatten();
    let high = words.clone().fold(icon, |sum, (style, text)| {
        sum + gap + sheet.measure(style, text, widest).1
    });
    let mut at = (height - high) / 2.0;
    picture_icon(sheet, (width - icon) / 2.0, at, icon);
    at += icon;
    for (style, text) in words {
        at += gap;
        at += sheet.write(style, text, side, at, widest);
    }
}

/// Colors of its own for each key, so that places tell apart.
fn shades(key: &str) -> (Rgba, Rgba) {
    let hash = key
        .chars()
        .fold(0_u64, |hash, letter| (hash * 31 + u64::from(letter)) % 3600);
    let hue = (hash as f64 * 137.5) % 360.0;
    let shade = |turn: f64, saturation: f32, lightness: f32| {
        Rgba::from(Hsla {
            h: ((hue + turn) % 360.0).round() as f32 / 360.0,
            s: saturation,
            l: lightness,
            a: 1.0,
        })
    };
    (shade(0.0, 0.24, 0.34), shade(28.0, 0.30, 0.15))
}

fn dark(color: Rgba, amount: f32) -> Rgba {
    Rgba {
        r: color.r * amount,
        g: color.g * amount,
        b: color.b * amount,
        a: 1.0,
    }
}

fn faded(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: color.a * alpha,
        ..color
    }
}

fn paint_color(color: Rgba) -> Color {
    let part = |value: f32| value.clamp(0.0, 1.0);
    Color::from_rgba(part(color.r), part(color.g), part(color.b), part(color.a))
        .expect("parts between 0 and 1")
}

fn solid(color: Rgba) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(paint_color(color));
    paint
}

fn gradient((start, end): (Point, Point), from: Rgba, to: Rgba) -> Paint<'static> {
    let stops = vec![
        GradientStop::new(0.0, paint_color(from)),
        GradientStop::new(1.0, paint_color(to)),
    ];
    match LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity()) {
        Some(shader) => Paint {
            shader,
            ..Paint::default()
        },
        None => solid(from),
    }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::from_xywh(x, y, width.max(0.01), height.max(0.01)).expect("a box above zero")
}

/// How far a Bézier's handles reach on a quarter of a circle.
const ROUND: f32 = 0.5523;

fn rounded(x: f32, y: f32, width: f32, height: f32, radius: f32) -> tiny_skia::Path {
    let r = radius.min(width / 2.0).min(height / 2.0);
    let (right, bottom, k) = (x + width, y + height, r * (1.0 - ROUND));
    let mut path = PathBuilder::new();
    path.move_to(x + r, y);
    path.line_to(right - r, y);
    path.cubic_to(right - k, y, right, y + k, right, y + r);
    path.line_to(right, bottom - r);
    path.cubic_to(right, bottom - k, right - k, bottom, right - r, bottom);
    path.line_to(x + r, bottom);
    path.cubic_to(x + k, bottom, x, bottom - k, x, bottom - r);
    path.line_to(x, y + r);
    path.cubic_to(x, y + k, x + k, y, x + r, y);
    path.close();
    path.finish().expect("a box")
}

fn shoulders(x: f32, y: f32, width: f32, bottom: f32, radius: f32) -> tiny_skia::Path {
    let r = radius.min(width / 2.0);
    let (right, k) = (x + width, r * (1.0 - ROUND));
    let mut path = PathBuilder::new();
    path.move_to(x, bottom);
    path.line_to(x, y + r);
    path.cubic_to(x, y + k, x + k, y, x + r, y);
    path.line_to(right - r, y);
    path.cubic_to(right - k, y, right, y + k, right, y + r);
    path.line_to(right, bottom);
    path.finish().expect("shoulders")
}

/// The player's `gallery` icon, drawn on 24 × 24.
fn picture_icon(sheet: &mut Sheet, x: f32, y: f32, size: f32) {
    let scale = size / 24.0;
    let at = Transform::from_scale(scale, scale).post_translate(x, y);
    let paint = solid(faded(INK, 0.6));
    let mut hills = PathBuilder::new();
    hills.move_to(21.0, 16.0);
    hills.line_to(16.0, 11.0);
    hills.line_to(8.0, 19.0);
    let sun = PathBuilder::from_circle(8.5, 10.0, 1.5);
    let paths = [
        Some(rounded(3.0, 5.0, 18.0, 14.0, 2.0)),
        sun,
        hills.finish(),
    ];
    for path in paths.iter().flatten() {
        sheet.stroke(path, &paint, 1.75, at);
    }
}

/// How words are written.
#[derive(Debug, Clone, Copy)]
struct Words {
    size: f32,
    weight: u16,
    color: Rgba,
    centered: bool,
    /// The most lines there are.
    lines: usize,
}

impl Default for Words {
    fn default() -> Self {
        Self {
            size: 16.0,
            weight: 400,
            color: INK,
            centered: false,
            lines: usize::MAX,
        }
    }
}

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
        let metrics = Metrics::new(words.size.max(1.0), words.size.max(1.0) * 1.33);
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

/// A card being drawn.
struct Sheet {
    pixels: Pixmap,
}

impl Sheet {
    fn size(&self) -> (f32, f32) {
        (self.pixels.width() as f32, self.pixels.height() as f32)
    }

    fn fill(&mut self, path: &tiny_skia::Path, paint: &Paint<'_>) {
        let identity = Transform::identity();
        self.pixels
            .fill_path(path, paint, FillRule::Winding, identity, None);
    }

    fn stroke(&mut self, path: &tiny_skia::Path, paint: &Paint<'_>, width: f32, at: Transform) {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pixels.stroke_path(path, paint, &stroke, at, None);
    }

    /// How long and high `text` is.
    fn measure(&self, words: &Words, text: &str, width: f32) -> (f32, f32) {
        let mut pen = pen().lock().unwrap_or_else(PoisonError::into_inner);
        extent(&pen.lay_out(words, text, width))
    }

    /// Writes `text` with its upper left corner at `x`, `y`, broken into lines
    /// of at most `width`, and returns its height.
    fn write(&mut self, words: &Words, text: &str, x: f32, y: f32, width: f32) -> f32 {
        let mut pen = pen().lock().unwrap_or_else(PoisonError::into_inner);
        let mut buffer = pen.lay_out(words, text, width);
        let (_, high) = extent(&buffer);
        let Pen { fonts, glyphs } = &mut *pen;
        let part = |value: f32| (value * 255.0).round() as u8;
        let Rgba { r, g, b, a } = words.color;
        let ink = cosmic_text::Color::rgba(part(r), part(g), part(b), part(a));
        let (columns, rows) = (self.pixels.width() as i32, self.pixels.height() as i32);
        let (left, top) = (x.round() as i32, y.round() as i32);
        let pixels = self.pixels.data_mut();
        buffer.draw(fonts, glyphs, ink, |x, y, width, height, color| {
            for (dx, dy) in
                (0..height as i32).flat_map(|dy| (0..width as i32).map(move |dx| (dx, dy)))
            {
                let (x, y) = (left + x + dx, top + y + dy);
                if (0..columns).contains(&x) && (0..rows).contains(&y) {
                    let at = (y * columns + x) as usize * 4;
                    let under = &mut pixels[at..at + 4];
                    let alpha = u32::from(color.a());
                    let over = [color.r(), color.g(), color.b(), 255];
                    for (under, over) in under.iter_mut().zip(over) {
                        let sum = u32::from(over) * alpha + u32::from(*under) * (255 - alpha);
                        *under = ((sum + 127) / 255) as u8;
                    }
                }
            }
        });
        high
    }
}

fn extent(buffer: &Buffer) -> (f32, f32) {
    buffer.layout_runs().fold((0.0, 0.0), |(long, high), run| {
        (f32::max(long, run.line_w), high + run.line_height)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_fills_its_card_and_says_what_it_is() {
        let card = |description: Option<&str>| Card::Place {
            kind: "Background".into(),
            key: "post_office".into(),
            description: description.map(str::to_owned),
        };
        let plain = card(None).draw(960, 540);
        assert!(plain.pixels().iter().all(|pixel| pixel.alpha() == 255));
        let told = card(Some("A small post office on a hill")).draw(960, 540);
        assert_ne!(plain.data(), told.data());
        // Another place has other colors.
        assert_ne!(shades("post_office"), shades("shore"));
    }

    #[test]
    fn a_figure_stands_free() {
        let card = Card::Figure {
            name: "凛".into(),
            color: "#f472b6".into(),
            expression: "shy".into(),
            note: Some("Turned half away ".repeat(20)),
        };
        let pixels = card.draw(253, 486);
        let alpha = |x: u32, y: u32| pixels.pixel(x, y).expect("inside").alpha();
        assert_eq!((alpha(1, 1), alpha(251, 60)), (0, 0));
        assert_eq!((alpha(126, 60), alpha(126, 485)), (255, 255));
    }

    #[test]
    fn a_card_of_no_size_is_still_a_card() {
        let card = Card::Figure {
            name: String::new(),
            color: "none".into(),
            expression: String::new(),
            note: None,
        };
        assert_eq!(card.draw(0, 0).width(), 1);
    }
}
