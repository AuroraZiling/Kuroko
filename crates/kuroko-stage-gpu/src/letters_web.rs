//! Writes on cards with the fonts of the browser, which gives nobody the files
//! of them: a canvas of its own draws the lines.

use nsh_core::Rgba;
use tiny_skia::Pixmap;
use unicode_linebreak::{BreakOpportunity, linebreaks};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{OffscreenCanvas, OffscreenCanvasRenderingContext2d};

use crate::card::{LINE, Words};

/// What NSH writes with on the web where a theme names no font.
const FONTS: &str = r#"-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif"#;

type Pen = OffscreenCanvasRenderingContext2d;

/// A canvas of that size to write on with `words`.
fn pen(words: &Words, width: u32, height: u32) -> Result<Pen, JsValue> {
    let canvas = OffscreenCanvas::new(width.max(1), height.max(1))?;
    let pen = canvas.get_context("2d")?.ok_or("no canvas to write on")?;
    let pen: Pen = pen.dyn_into().map_err(JsValue::from)?;
    let (size, weight) = (words.size.max(1.0), words.weight);
    pen.set_font(&format!("{weight} {size}px {FONTS}"));
    if words.centered {
        pen.set_text_align("center");
    }
    let part = |value: f32| (value * 255.0).round();
    let Rgba { r, g, b, .. } = words.color;
    pen.set_fill_style_str(&format!("rgb({} {} {})", part(r), part(g), part(b)));
    Ok(pen)
}

fn length(pen: &Pen, text: &str) -> f32 {
    pen.measure_text(text)
        .map_or(0.0, |found| found.width() as f32)
}

/// `text` in at most `most` lines that fit into `width`; the last one says
/// when there would be more.
fn broken(text: &str, width: f32, most: usize, length: impl Fn(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut from = 0;
    for (to, found) in linebreaks(text) {
        let piece = &text[from..to];
        from = to;
        let longer = format!("{line}{piece}");
        if length(longer.trim_end()) <= width {
            line = longer;
        } else {
            if !line.is_empty() {
                lines.push(std::mem::take(&mut line));
            }
            // A word that is too long by itself is broken anywhere.
            for letter in piece.chars() {
                line.push(letter);
                if !letter.is_whitespace() && length(&line) > width && line.chars().count() > 1 {
                    line.pop();
                    lines.push(std::mem::replace(&mut line, letter.to_string()));
                }
            }
        }
        if found == BreakOpportunity::Mandatory {
            lines.push(std::mem::take(&mut line));
        }
    }
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            while !last.is_empty() && length(&format!("{}…", last.trim_end())) > width {
                last.pop();
            }
            last.truncate(last.trim_end().len());
            last.push('…');
        }
    }
    for line in &mut lines {
        line.truncate(line.trim_end().len());
    }
    lines
}

/// How long and high `text` is in lines of at most `width`.
pub(crate) fn measure(words: &Words, text: &str, width: f32) -> (f32, f32) {
    let Ok(pen) = pen(words, 1, 1) else {
        return (0.0, 0.0);
    };
    let length = |text: &str| length(&pen, text);
    let lines = broken(text, width, words.lines, length);
    let long = lines.iter().map(|line| length(line)).fold(0.0, f32::max);
    (long, lines.len() as f32 * words.size.max(1.0) * LINE)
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
    let (_, high) = measure(words, text, width);
    if let Err(error) = written(pixels, words, text, (x, y), (width, high)) {
        log::error!("a card stays without its words: {error:?}");
    }
    high
}

fn written(
    pixels: &mut Pixmap,
    words: &Words,
    text: &str,
    (x, y): (f32, f32),
    (width, high): (f32, f32),
) -> Result<(), JsValue> {
    // Some letters reach out of their line.
    let edge = words.size.ceil().max(1.0);
    let size = [width, high].map(|side| (side + edge * 2.0).ceil() as u32);
    let pen = pen(words, size[0], size[1])?;
    let metrics = pen.measure_text("x")?;
    let (up, down) = (
        metrics.font_bounding_box_ascent() as f32,
        metrics.font_bounding_box_descent() as f32,
    );
    let line = words.size.max(1.0) * LINE;
    // As browsers do, on whole pixels up and down and anywhere along the line.
    let (left, top) = ((x - edge).floor(), (y - edge).floor());
    let base = y - top + (line - up - down) / 2.0 + up;
    let start = x - left + if words.centered { width / 2.0 } else { 0.0 };
    let lines = broken(text, width, words.lines, |text| length(&pen, text));
    for (row, text) in lines.iter().enumerate() {
        pen.fill_text(
            text,
            start.into(),
            (base + line * row as f32).round().into(),
        )?;
    }
    let drawn = pen.get_image_data(0.0, 0.0, size[0].into(), size[1].into())?;
    let columns = pixels.width() as i32;
    let rows = pixels.height() as i32;
    let (left, top) = (left as i32, top as i32);
    let under = pixels.data_mut();
    for (at, over) in drawn.data().as_chunks::<4>().0.iter().enumerate() {
        let (x, y) = (
            left + at as i32 % size[0] as i32,
            top + at as i32 / size[0] as i32,
        );
        if over[3] > 0 && (0..columns).contains(&x) && (0..rows).contains(&y) {
            let at = (y * columns + x) as usize * 4;
            let alpha = (f32::from(over[3]) * words.color.a).round() as u32;
            let over = [over[0], over[1], over[2], 255];
            crate::card::lay(&mut under[at..at + 4], over, alpha);
        }
    }
    Ok(())
}
