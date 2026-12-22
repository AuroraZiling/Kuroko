//! Pictures of what the Studio shows, for agents that look at the stage.
//!
//! NSH has no way for an app to picture itself, so this asks the system for
//! the window's pixels, on Windows so far. Only the asked part is kept: what
//! else is on the page or on the screen is nobody's business.

use std::path::Path;

/// A part of the window, in its points.
#[derive(Debug, Clone, Copy, PartialEq, serde::Deserialize)]
pub struct Part {
    /// From the window's left edge.
    pub x: f64,
    /// From its top edge.
    pub y: f64,
    /// How wide it is.
    pub width: f64,
    /// How high it is.
    pub height: f64,
    /// Pixels per point.
    pub scale: f64,
}

/// Pixels, three bytes each, row by row from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// Pixels in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Red, green and blue.
    pub rgb: Vec<u8>,
}

/// Writes a PNG of a part of the Studio's window to `file` once the part
/// stands still, and returns its width and height.
pub fn write(part: Part, file: &Path) -> Result<(u32, u32), String> {
    let picture = still(part)?;
    let size = (picture.width, picture.height);
    save(&picture, file).map_err(|error| format!("the picture was not written: {error}"))?;
    Ok(size)
}

/// The part once two looks at it are nearly the same: pictures load and people
/// walk in after a beat came up. The mark after a line always moves a little,
/// and weather never ends, so this does not wait for long.
#[cfg(windows)]
fn still(part: Part) -> Result<Picture, String> {
    use std::{
        thread,
        time::{Duration, Instant},
    };
    const BETWEEN: Duration = Duration::from_millis(120);
    const LONGEST: Duration = Duration::from_millis(1800);
    let began = Instant::now();
    let mut last = windows::look(part)?;
    loop {
        thread::sleep(BETWEEN);
        let now = windows::look(part)?;
        if alike(&last, &now) || began.elapsed() > LONGEST {
            return Ok(now);
        }
        last = now;
    }
}

/// Whether hardly anything differs.
#[cfg(any(windows, test))]
fn alike(a: &Picture, b: &Picture) -> bool {
    /// What the eye does not see.
    const NOISE: u8 = 12;
    let differ = a.rgb.iter().zip(&b.rgb);
    let differ = differ.filter(|(a, b)| a.abs_diff(**b) > NOISE).count();
    a.rgb.len() == b.rgb.len() && differ * 500 <= a.rgb.len()
}

#[cfg(not(windows))]
fn still(_: Part) -> Result<Picture, String> {
    Err("Studio takes pictures of the stage on Windows only".to_owned())
}

#[cfg(windows)]
fn save(picture: &Picture, file: &Path) -> std::io::Result<()> {
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, picture.width, picture.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
    let written = writer.write_image_data(&picture.rgb);
    written.map_err(std::io::Error::other)?;
    writer.finish().map_err(std::io::Error::other)?;
    std::fs::write(file, bytes)
}

#[cfg(not(windows))]
fn save(_: &Picture, _: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(windows)]
mod windows {
    use ::windows::{
        Win32::{
            Foundation::{HWND, LPARAM, RECT},
            Graphics::Gdi::{
                BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection,
                DIB_RGB_COLORS, DeleteDC, DeleteObject, SelectObject,
            },
            Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow},
            UI::WindowsAndMessaging::{
                EnumWindows, GetClientRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
            },
        },
        core::BOOL,
    };

    use super::{Part, Picture};

    /// Only what is inside the frame (`PW_CLIENTONLY`), as the compositor
    /// has it (`PW_RENDERFULLCONTENT`).
    const FLAGS: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(1 | 2);

    /// The part of the window as it is now, whether something covers the
    /// window or not.
    pub(super) fn look(part: Part) -> Result<Picture, String> {
        let window = window().ok_or("Studio has no window on the screen: it may be minimized")?;
        let (width, height) = size(window);
        let pixels = pixels(window, width, height)?;
        let inside = |points: f64, most: i32| ((points * part.scale).round() as i32).clamp(0, most);
        let (left, right) = (inside(part.x, width), inside(part.x + part.width, width));
        let (top, bottom) = (inside(part.y, height), inside(part.y + part.height, height));
        if left >= right || top >= bottom {
            return Err("the stage is not on the screen".to_owned());
        }
        let mut rgb = Vec::with_capacity(((right - left) * (bottom - top) * 3) as usize);
        for row in top..bottom {
            let start = (row * width) as usize;
            let row = &pixels[start + left as usize..start + right as usize];
            rgb.extend(row.iter().flat_map(|pixel| {
                let [blue, green, red, _] = pixel.to_le_bytes();
                [red, green, blue]
            }));
        }
        Ok(Picture {
            width: (right - left) as u32,
            height: (bottom - top) as u32,
            rgb,
        })
    }

    /// The largest window of this program: menus and tooltips are smaller
    /// ones.
    fn window() -> Option<HWND> {
        unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
            // SAFETY: `found` is the vector below, for as long as it is asked.
            let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
            let mut process = 0;
            // SAFETY: plain questions about a window that is being listed.
            unsafe {
                GetWindowThreadProcessId(window, Some(&mut process));
                if process == std::process::id()
                    && IsWindowVisible(window).as_bool()
                    && !IsIconic(window).as_bool()
                {
                    found.push(window);
                }
            }
            true.into()
        }
        let mut found: Vec<HWND> = Vec::new();
        // SAFETY: `each` gets the vector only until this returns.
        unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) }.ok()?;
        found.into_iter().max_by_key(|window| {
            let (width, height) = size(*window);
            i64::from(width) * i64::from(height)
        })
    }

    fn size(window: HWND) -> (i32, i32) {
        let mut rect = RECT::default();
        // SAFETY: a question; a window that is gone leaves the rectangle empty.
        let _ = unsafe { GetClientRect(window, &mut rect) };
        (rect.right, rect.bottom)
    }

    fn pixels(window: HWND, width: i32, height: i32) -> Result<Vec<u32>, String> {
        let trouble = |error: ::windows::core::Error| format!("the window has no picture: {error}");
        if width <= 0 || height <= 0 {
            return Err("Studio's window is empty".to_owned());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // From the top.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: the bitmap is selected into the context for as long as it is
        // drawn into, its bits are read before it is deleted, and it has
        // `width * height` pixels of four bytes, as `info` says.
        unsafe {
            let context = CreateCompatibleDC(None);
            let bitmap =
                match CreateDIBSection(Some(context), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                    Ok(bitmap) => bitmap,
                    Err(error) => {
                        let _ = DeleteDC(context);
                        return Err(trouble(error));
                    }
                };
            let before = SelectObject(context, bitmap.into());
            let drawn = PrintWindow(window, context, FLAGS).ok();
            let count = width as usize * height as usize;
            let pixels = std::slice::from_raw_parts(bits.cast::<u32>(), count).to_vec();
            SelectObject(context, before);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(context);
            drawn.map(|()| pixels).map_err(trouble)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(change: impl Fn(usize) -> u8) -> Picture {
        Picture {
            width: 100,
            height: 100,
            rgb: (0..30_000).map(change).collect(),
        }
    }

    #[test]
    fn a_small_mark_may_move() {
        let calm = picture(|_| 40);
        assert!(alike(&calm, &picture(|_| 45)));
        assert!(alike(&calm, &picture(|i| if i < 30 { 200 } else { 40 })));
        assert!(!alike(&calm, &picture(|i| if i < 600 { 200 } else { 40 })));
        assert!(!alike(&calm, &picture(|_| 60)));
    }

    #[cfg(windows)]
    #[test]
    fn a_picture_is_a_png() {
        let folder = crate::workspace::tests::Folder::new("capture");
        let file = folder.0.join("stage.png");
        save(&picture(|i| (i % 251) as u8), &file).expect("written");
        let decoder = png::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(file).expect("there"),
        ));
        let mut reader = decoder.read_info().expect("a PNG");
        let mut rgb = vec![0; reader.output_buffer_size().expect("a size")];
        reader.next_frame(&mut rgb).expect("a frame");
        assert_eq!(rgb, picture(|i| (i % 251) as u8).rgb);
    }
}
