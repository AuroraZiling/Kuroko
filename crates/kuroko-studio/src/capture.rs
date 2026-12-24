//! Pictures for agents that look at the game.
//!
//! The stage alone is drawn once more, without a window, as `kuroko render`
//! does. For the words on it, or Studio around it, the system is asked for the
//! window's pixels, since NSH has no way for an app to picture itself. What
//! else is on the screen is nobody's business.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use kuroko_stage_gpu::{Offscreen, StageExtras};
use kuroko_vm::StageSnapshot;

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

/// Draws the stage of `snapshot` off screen, `width` pixels wide, into the PNG
/// `file`, and returns its width and height. The game's files are in `root`, and
/// `extras` has what it brings itself.
pub fn stage(
    root: &Path,
    extras: StageExtras,
    snapshot: StageSnapshot,
    width: u32,
    file: &Path,
) -> Result<(u32, u32), String> {
    let drawn = Offscreen::open()
        .and_then(|card| card.still(snapshot, root, extras, width))
        .map_err(|error| error.to_string())?;
    let picture = Picture {
        width: drawn.width(),
        height: drawn.height(),
        rgb: drawn
            .pixels()
            .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
            .collect(),
    };
    write(&picture, file)
}

/// Writes a PNG of Studio's window, or of a part of it, to `file` once it
/// stands still, and returns its width and height.
pub fn window(part: Option<Part>, file: &Path) -> Result<(u32, u32), String> {
    write(&still(part)?, file)
}

fn write(picture: &Picture, file: &Path) -> Result<(u32, u32), String> {
    save(picture, file).map_err(|error| format!("the picture was not written: {error}"))?;
    Ok((picture.width, picture.height))
}

/// The part once two looks at it are nearly the same: pictures load and people
/// walk in after a beat came up. The mark after a line always moves a little,
/// and weather never ends, so this does not wait for long.
fn still(part: Option<Part>) -> Result<Picture, String> {
    const BETWEEN: Duration = Duration::from_millis(120);
    const LONGEST: Duration = Duration::from_millis(1800);
    let look = || {
        let whole = system::look()?;
        part.map_or(Ok(whole.clone()), |part| cut(&whole, part))
    };
    let began = Instant::now();
    let mut last = look()?;
    loop {
        thread::sleep(BETWEEN);
        let now = look()?;
        if alike(&last, &now) || began.elapsed() > LONGEST {
            return Ok(now);
        }
        last = now;
    }
}

/// What is in `part` of the window.
fn cut(whole: &Picture, part: Part) -> Result<Picture, String> {
    let inside =
        |points: f64, most: u32| (points * part.scale).round().clamp(0.0, f64::from(most)) as usize;
    let (left, right) = (
        inside(part.x, whole.width),
        inside(part.x + part.width, whole.width),
    );
    let (top, bottom) = (
        inside(part.y, whole.height),
        inside(part.y + part.height, whole.height),
    );
    if left >= right || top >= bottom {
        return Err("the stage is not on the screen".to_owned());
    }
    let row = whole.width as usize * 3;
    let rows = whole.rgb.chunks_exact(row).skip(top).take(bottom - top);
    Ok(Picture {
        width: (right - left) as u32,
        height: (bottom - top) as u32,
        rgb: rows
            .flat_map(|row| &row[left * 3..right * 3])
            .copied()
            .collect(),
    })
}

/// Whether hardly anything differs.
fn alike(a: &Picture, b: &Picture) -> bool {
    /// What the eye does not see.
    const NOISE: u8 = 12;
    let differ = a.rgb.iter().zip(&b.rgb);
    let differ = differ.filter(|(a, b)| a.abs_diff(**b) > NOISE).count();
    a.rgb.len() == b.rgb.len() && differ * 500 <= a.rgb.len()
}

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

/// The colors of rows of pixels that are four bytes each, blue first, as all
/// three systems have them. A row may have more bytes than its pixels need.
fn from_bgra(bytes: &[u8], row: usize, width: usize, height: usize) -> Picture {
    let rows = bytes.chunks(row).take(height);
    let pixels = rows.flat_map(|row| row.as_chunks().0.iter().take(width));
    Picture {
        width: width as u32,
        height: height as u32,
        rgb: pixels
            .flat_map(|[blue, green, red, _]| [*red, *green, *blue])
            .collect(),
    }
}

/// The compositor has the picture of the window.
#[cfg(windows)]
mod system {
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

    use super::Picture;

    /// Only what is inside the frame (`PW_CLIENTONLY`), as the compositor
    /// has it (`PW_RENDERFULLCONTENT`).
    const FLAGS: PRINT_WINDOW_FLAGS = PRINT_WINDOW_FLAGS(1 | 2);

    /// Studio's window as it is now, whether something covers it or not.
    pub(super) fn look() -> Result<Picture, String> {
        let window = window().ok_or("Studio has no window on the screen: it may be minimized")?;
        let (width, height) = size(window);
        let bytes = pixels(window, width, height)?;
        let (width, height) = (width as usize, height as usize);
        Ok(super::from_bgra(&bytes, width * 4, width, height))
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

    fn pixels(window: HWND, width: i32, height: i32) -> Result<Vec<u8>, String> {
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
            let count = width as usize * height as usize * 4;
            let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), count).to_vec();
            SelectObject(context, before);
            let _ = DeleteObject(bitmap.into());
            let _ = DeleteDC(context);
            drawn.map(|()| pixels).map_err(trouble)
        }
    }
}

/// The window server has the picture of every window. A program may see its own
/// without asking for a permission.
#[cfg(target_os = "macos")]
mod system {
    use objc2_core_foundation::{
        CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
    };
    use objc2_core_graphics::{
        CGDataProvider, CGImage, CGImageByteOrderInfo, CGWindowImageOption,
        CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID, kCGWindowBounds,
        kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
    };

    use super::Picture;

    type Facts = CFDictionary<CFString, CFType>;

    /// Studio's window as it is now, whether something covers it or not.
    pub(super) fn look() -> Result<Picture, String> {
        let window = window().ok_or("Studio has no window on the screen: it may be minimized")?;
        let anywhere = CGRect {
            origin: CGPoint {
                x: f64::INFINITY,
                y: f64::INFINITY,
            },
            size: CGSize {
                width: 0.0,
                height: 0.0,
            },
        };
        // What takes its place pictures the windows of others, for which it
        // needs a permission that this does not.
        #[expect(deprecated)]
        let taken = objc2_core_graphics::CGWindowListCreateImage(
            anywhere,
            CGWindowListOption::OptionIncludingWindow,
            window,
            CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution,
        );
        let image = taken.ok_or("the window has no picture")?;
        let image = Some(&*image);
        let little = CGImage::byte_order_info(image) == CGImageByteOrderInfo::Order32Little;
        if CGImage::bits_per_pixel(image) != 32 || !little {
            return Err("the window's picture has colors of another kind".to_owned());
        }
        let provider = CGImage::data_provider(image);
        let data = CGDataProvider::data(provider.as_deref()).ok_or("the window has no picture")?;
        Ok(super::from_bgra(
            &data.to_vec(),
            CGImage::bytes_per_row(image),
            CGImage::width(image),
            CGImage::height(image),
        ))
    }

    /// The largest ordinary window of this program: menus and tooltips lie in
    /// layers above them.
    fn window() -> Option<u32> {
        let shown =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let windows = CGWindowListCopyWindowInfo(shown, kCGNullWindowID)?;
        // SAFETY: the system documents a list of dictionaries, whose keys are
        // strings.
        let windows = unsafe { windows.cast_unchecked::<Facts>() };
        // SAFETY: these are constants of the system.
        let (owner, layer, id, bounds) = unsafe {
            (
                kCGWindowOwnerPID,
                kCGWindowLayer,
                kCGWindowNumber,
                kCGWindowBounds,
            )
        };
        let ours = windows.iter().filter(|window| {
            number(window, owner) == Some(f64::from(std::process::id()))
                && number(window, layer) == Some(0.0)
        });
        let largest = ours.max_by(|a, b| area(a, bounds).total_cmp(&area(b, bounds)))?;
        Some(number(&largest, id)? as u32)
    }

    fn number(facts: &Facts, key: &CFString) -> Option<f64> {
        let value: CFRetained<CFType> = facts.get(key)?;
        value.downcast_ref::<CFNumber>()?.as_f64()
    }

    fn area(facts: &Facts, bounds: &CFString) -> f64 {
        let Some(Ok(bounds)) = facts.get(bounds).map(|it| it.downcast::<CFDictionary>()) else {
            return 0.0;
        };
        // SAFETY: a rectangle is written as numbers by their names.
        let bounds = unsafe { bounds.cast_unchecked::<CFString, CFType>() };
        let side = |name| number(bounds, &CFString::from_static_str(name)).unwrap_or_default();
        side("Width") * side("Height")
    }
}

/// GTK draws the window's contents once more into a picture. Under Wayland
/// nobody can ask the screen for them.
///
/// NSH's app has GTK in it, but this crate is also in tests and tools that do
/// not: its functions are looked up in the running program.
#[cfg(target_os = "linux")]
mod system {
    use std::{
        ffi::{c_int, c_uint, c_void},
        sync::mpsc::{self, Sender},
        time::Duration,
    };

    use super::Picture;

    /// How long the window's thread may be busy with something else.
    const PATIENCE: Duration = Duration::from_secs(10);

    type Object = *mut c_void;
    /// Left, top, width and height: a `graphene_rect_t`.
    type Rect = [f32; 4];

    macro_rules! functions {
        ($($name:ident: fn($($given:ty),*) -> $gives:ty;)*) => {
            /// What is needed of GTK and the libraries below it, as their
            /// headers declare it.
            struct Gtk {
                $($name: unsafe extern "C" fn($($given),*) -> $gives,)*
            }

            impl Gtk {
                /// Those of this program; `None` when it is no GTK app.
                fn here() -> Option<Self> {
                    Some(Self {
                        $($name: {
                            let name = concat!(stringify!($name), "\0");
                            // SAFETY: a question, with a name that ends in a zero.
                            let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr().cast()) };
                            if found.is_null() {
                                return None;
                            }
                            // SAFETY: the function of this name has these types.
                            unsafe {
                                std::mem::transmute::<
                                    *mut c_void,
                                    unsafe extern "C" fn($($given),*) -> $gives,
                                >(found)
                            }
                        },)*
                    })
                }
            }
        };
    }

    functions! {
        g_timeout_add: fn(c_uint, unsafe extern "C" fn(Object) -> c_int, Object) -> c_uint;
        g_object_unref: fn(Object) -> ();
        g_list_model_get_n_items: fn(Object) -> c_uint;
        g_list_model_get_item: fn(Object, c_uint) -> Object;
        gtk_window_get_toplevels: fn() -> Object;
        gtk_widget_get_mapped: fn(Object) -> c_int;
        gtk_widget_get_width: fn(Object) -> c_int;
        gtk_widget_get_height: fn(Object) -> c_int;
        gtk_widget_get_scale_factor: fn(Object) -> c_int;
        gtk_widget_paintable_new: fn(Object) -> Object;
        gtk_native_get_renderer: fn(Object) -> Object;
        gtk_snapshot_new: fn() -> Object;
        gtk_snapshot_free_to_node: fn(Object) -> Object;
        gdk_paintable_snapshot: fn(Object, Object, f64, f64) -> ();
        gsk_renderer_render_texture: fn(Object, Object, *const Rect) -> Object;
        gsk_render_node_unref: fn(Object) -> ();
        gdk_texture_get_width: fn(Object) -> c_int;
        gdk_texture_get_height: fn(Object) -> c_int;
        gdk_texture_download: fn(Object, *mut u8, usize) -> ();
    }

    /// Studio's window as it is now, whether something covers it or not.
    pub(super) fn look() -> Result<Picture, String> {
        let gtk = Gtk::here().ok_or("Studio has no window")?;
        let (say, hear) = mpsc::channel::<Result<Picture, String>>();
        let say = Box::into_raw(Box::new(say)).cast();
        // SAFETY: widgets belong to the thread of GTK's loop, which calls
        // `draw` once with what `say` was made from.
        unsafe { (gtk.g_timeout_add)(0, draw, say) };
        hear.recv_timeout(PATIENCE)
            .map_err(|_| "Studio's window is busy".to_owned())?
    }

    /// Runs on the thread the widgets belong to, once.
    unsafe extern "C" fn draw(say: Object) -> c_int {
        // SAFETY: `look` gave it away to this one call.
        let say = unsafe { Box::from_raw(say.cast::<Sender<Result<Picture, String>>>()) };
        let drawn = Gtk::here().ok_or_else(|| "Studio has no window".to_owned());
        // SAFETY: this is the thread of GTK's loop.
        let drawn = drawn.and_then(|gtk| unsafe { gtk.largest() });
        let _ = say.send(drawn);
        0
    }

    impl Gtk {
        /// The largest window that is shown: menus and tooltips are in the
        /// windows they belong to.
        ///
        /// # Safety
        ///
        /// Only on the thread of GTK's loop.
        unsafe fn largest(&self) -> Result<Picture, String> {
            // SAFETY: the list is GTK's own. What it hands out is given back
            // below, after the last use.
            unsafe {
                let windows = (self.gtk_window_get_toplevels)();
                let count = (self.g_list_model_get_n_items)(windows);
                let windows: Vec<Object> = (0..count)
                    .map(|at| (self.g_list_model_get_item)(windows, at))
                    .collect();
                let area = |window: Object| {
                    i64::from((self.gtk_widget_get_width)(window))
                        * i64::from((self.gtk_widget_get_height)(window))
                };
                let shown = windows
                    .iter()
                    .copied()
                    .filter(|window| (self.gtk_widget_get_mapped)(*window) != 0);
                let largest = shown.max_by_key(|window| area(*window));
                let drawn = largest
                    .ok_or_else(|| {
                        "Studio has no window on the screen: it may be minimized".to_owned()
                    })
                    .and_then(|window| self.picture(window));
                windows
                    .iter()
                    .for_each(|window| (self.g_object_unref)(*window));
                drawn
            }
        }

        /// # Safety
        ///
        /// Only on the thread of GTK's loop, with a window that is shown.
        unsafe fn picture(&self, window: Object) -> Result<Picture, String> {
            // SAFETY: each object is given back once, after its last use; the
            // snapshot is taken by what makes a node of it.
            unsafe {
                let renderer = (self.gtk_native_get_renderer)(window);
                if renderer.is_null() {
                    return Err("Studio's window is not drawn yet".to_owned());
                }
                let scale = f64::from((self.gtk_widget_get_scale_factor)(window).max(1));
                let width = f64::from((self.gtk_widget_get_width)(window)) * scale;
                let height = f64::from((self.gtk_widget_get_height)(window)) * scale;
                let snapshot = (self.gtk_snapshot_new)();
                let paintable = (self.gtk_widget_paintable_new)(window);
                (self.gdk_paintable_snapshot)(paintable, snapshot, width, height);
                let node = (self.gtk_snapshot_free_to_node)(snapshot);
                (self.g_object_unref)(paintable);
                if node.is_null() {
                    return Err("Studio's window is empty".to_owned());
                }
                let whole: Rect = [0.0, 0.0, width as f32, height as f32];
                let texture = (self.gsk_renderer_render_texture)(renderer, node, &whole);
                (self.gsk_render_node_unref)(node);
                if texture.is_null() {
                    return Err("the window has no picture".to_owned());
                }
                let width = (self.gdk_texture_get_width)(texture).max(0) as usize;
                let height = (self.gdk_texture_get_height)(texture).max(0) as usize;
                let row = width * 4;
                let mut bytes = vec![0; row * height];
                (self.gdk_texture_download)(texture, bytes.as_mut_ptr(), row);
                (self.g_object_unref)(texture);
                if bytes.is_empty() {
                    return Err("Studio's window is empty".to_owned());
                }
                Ok(super::from_bgra(&bytes, row, width, height))
            }
        }
    }
}

/// Studio is a program of the three desktops.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod system {
    use super::Picture;

    pub(super) fn look() -> Result<Picture, String> {
        Err("this system gives no pictures of windows".to_owned())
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

    #[test]
    fn a_picture_is_a_png() {
        let folder = crate::workspace::tests::Folder::new("capture");
        let file = folder.0.join("stage.png");
        write(&picture(|i| (i % 251) as u8), &file).expect("written");
        let decoder = png::Decoder::new(std::io::BufReader::new(
            std::fs::File::open(file).expect("there"),
        ));
        let mut reader = decoder.read_info().expect("a PNG");
        let mut rgb = vec![0; reader.output_buffer_size().expect("a size")];
        reader.next_frame(&mut rgb).expect("a frame");
        assert_eq!(rgb, picture(|i| (i % 251) as u8).rgb);
    }

    #[test]
    fn a_part_is_cut_out_of_the_window() {
        // Three pixels a row, and one that is not theirs.
        let bytes: Vec<u8> = (0..2 * 4 * 4).collect();
        let whole = from_bgra(&bytes, 4 * 4, 3, 2);
        assert_eq!((whole.width, whole.height), (3, 2));
        assert_eq!(whole.rgb[..6], [2, 1, 0, 6, 5, 4]);
        let part = Part {
            x: 0.5,
            y: 0.5,
            width: 9.0,
            height: 0.5,
            scale: 2.0,
        };
        let right = cut(&whole, part).expect("a part");
        assert_eq!((right.width, right.height), (2, 1));
        assert_eq!(right.rgb, [22, 21, 20, 26, 25, 24]);
        let beside = Part { x: 40.0, ..part };
        assert!(cut(&whole, beside).is_err());
    }
}
