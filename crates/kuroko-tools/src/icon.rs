//! The icon of an exported game, in the form each system wants it.

use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

use anyhow::Context as _;
use image::{ImageBuffer, ImageFormat, Rgba, Rgba32FImage, RgbaImage, imageops};

use crate::files;

/// The sizes Windows shows at 100% to 200%, each with 32 bits a pixel; the
/// largest is a PNG.
const WINDOWS_SIZES: [u32; 7] = [16, 20, 24, 32, 40, 48, 64];
/// The pictures of an `.icns` file, all PNGs: what macOS calls each, and how
/// large it is.
const MACOS_SIZES: [(&[u8; 4], u32); 8] = [
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];
/// What browsers show in a tab, on an iPhone's home screen, and for an
/// installed page.
const WEB_SIZES: [u32; 4] = [32, 180, 192, 512];

/// A game's icon: a square picture, its colors multiplied with its alpha.
pub(crate) struct Icon {
    picture: Rgba32FImage,
}

impl Icon {
    /// Reads a picture. What is not square gets clear edges.
    pub(crate) fn read(path: &Path) -> anyhow::Result<Self> {
        let picture = image::open(path)
            .with_context(|| format!("cannot read the icon `{}`", path.display()))?
            .into_rgba8();
        let (width, height) = picture.dimensions();
        let side = width.max(height);
        let (left, top) = ((side - width) / 2, (side - height) / 2);
        let mut square: Rgba32FImage = ImageBuffer::new(side, side);
        for (x, y, Rgba([r, g, b, a])) in picture.enumerate_pixels() {
            let alpha = f32::from(*a) / 255.0;
            let [r, g, b] = [r, g, b].map(|c| f32::from(*c) / 255.0 * alpha);
            square.put_pixel(left + x, top + y, Rgba([r, g, b, alpha]));
        }
        Ok(Self { picture: square })
    }

    fn sized(&self, side: u32) -> RgbaImage {
        let filter = imageops::FilterType::Lanczos3;
        let picture = imageops::resize(&self.picture, side, side, filter);
        ImageBuffer::from_fn(side, side, |x, y| {
            let Rgba([r, g, b, alpha]) = *picture.get_pixel(x, y);
            let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
            let straight = |c: f32| if alpha > 0.0 { byte(c / alpha) } else { 0 };
            Rgba([straight(r), straight(g), straight(b), byte(alpha)])
        })
    }

    fn png(&self, side: u32) -> anyhow::Result<Vec<u8>> {
        let mut png = Vec::new();
        self.sized(side)
            .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
        Ok(png)
    }

    /// Writes it as a PNG.
    pub(crate) fn write_png(&self, path: &Path, side: u32) -> anyhow::Result<()> {
        files::write(path, self.png(side)?)
    }

    /// Writes what a page needs into `folder`: the sizes, and where each is.
    pub(crate) fn write_web(&self, folder: &Path) -> anyhow::Result<[(u32, String); 4]> {
        let icons = WEB_SIZES.map(|side| (side, format!("icons/{side}.png")));
        for (side, path) in &icons {
            self.write_png(&folder.join(path), *side)?;
        }
        Ok(icons)
    }

    /// Writes an `.icns` file.
    pub(crate) fn write_icns(&self, path: &Path) -> anyhow::Result<()> {
        let mut pictures = Vec::new();
        for (name, side) in MACOS_SIZES {
            let png = self.png(side)?;
            pictures.extend_from_slice(name);
            pictures.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
            pictures.extend_from_slice(&png);
        }
        let mut file = b"icns".to_vec();
        file.extend_from_slice(&(pictures.len() as u32 + 8).to_be_bytes());
        file.extend_from_slice(&pictures);
        files::write(path, file)
    }

    /// Writes an `.ico` file, which NSH shows on the windows of the program
    /// beside it, and on Windows puts the same into the program itself, where
    /// the Explorer looks for it.
    pub(crate) fn write_windows(&self, ico: &Path, program: &Path) -> anyhow::Result<()> {
        let mut pictures = Vec::new();
        for side in WINDOWS_SIZES {
            pictures.push((side, bitmap(&self.sized(side))));
        }
        pictures.push((256, self.png(256)?));

        let head = 6 + 16 * pictures.len();
        let mut at = head;
        let ends = pictures.iter().map(|(_, data)| {
            let start = at;
            at += data.len();
            (start as u32).to_le_bytes().to_vec()
        });
        let mut file = directory(&pictures, ends.collect());
        for (_, data) in &pictures {
            file.extend_from_slice(data);
        }
        files::write(ico, file)?;
        #[cfg(windows)]
        resources::put(program, &pictures)
            .with_context(|| format!("cannot put the icon into `{}`", program.display()))?;
        #[cfg(not(windows))]
        let _ = program;
        Ok(())
    }
}

/// What an `.ico` file and the resource of a program both start with. Their
/// entries end differently: with where a picture is, and with its number.
fn directory(pictures: &[(u32, Vec<u8>)], ends: Vec<Vec<u8>>) -> Vec<u8> {
    let mut directory = vec![0, 0, 1, 0];
    directory.extend_from_slice(&(pictures.len() as u16).to_le_bytes());
    for ((side, data), end) in pictures.iter().zip(ends) {
        // 0 is 256.
        let side = u8::try_from(*side).unwrap_or(0);
        // One plane of 32 bits.
        directory.extend_from_slice(&[side, side, 0, 0, 1, 0, 32, 0]);
        directory.extend_from_slice(&(data.len() as u32).to_le_bytes());
        directory.extend_from_slice(&end);
    }
    directory
}

/// A picture as Windows' icons have it: a header that counts the rows twice,
/// the rows from the lowest up, and an empty mask, as alpha says what is clear.
fn bitmap(picture: &RgbaImage) -> Vec<u8> {
    let (width, height) = picture.dimensions();
    let mut data = 40_u32.to_le_bytes().to_vec();
    data.extend_from_slice(&width.to_le_bytes());
    data.extend_from_slice(&(height * 2).to_le_bytes());
    data.extend_from_slice(&[1, 0, 32, 0]);
    data.resize(40, 0);
    for row in picture.rows().rev() {
        for Rgba([r, g, b, a]) in row {
            data.extend_from_slice(&[*b, *g, *r, *a]);
        }
    }
    let mask = width.div_ceil(32) * 4 * height;
    data.resize(data.len() + mask as usize, 0);
    data
}

#[cfg(windows)]
mod resources {
    use std::{os::windows::ffi::OsStrExt as _, path::Path};

    use windows::{
        Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW},
        core::PCWSTR,
    };

    const PICTURE: u16 = 3;
    const GROUP: u16 = 14;
    /// The icon a program of NSH gives its windows, and the first one there is,
    /// which the Explorer shows.
    const FIRST: u16 = 1;

    /// Puts an icon of `pictures` into `program`.
    pub(super) fn put(program: &Path, pictures: &[(u32, Vec<u8>)]) -> anyhow::Result<()> {
        let path: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
        let number = |number: u16| PCWSTR(usize::from(number) as *const u16);
        // SAFETY: the path ends with a zero and outlives the call.
        let update = unsafe { BeginUpdateResourceW(PCWSTR(path.as_ptr()), false) }?;
        let put = |kind: u16, id: u16, data: &[u8]| {
            let (start, length) = (data.as_ptr().cast(), data.len() as u32);
            // SAFETY: numbers stand for the type and the name, as
            // `MAKEINTRESOURCE` makes them, and the data is copied.
            unsafe { UpdateResourceW(update, number(kind), number(id), 0, Some(start), length) }
        };
        let ids = || (1_u16..).zip(pictures);
        let numbers = ids().map(|(id, _)| id.to_le_bytes().to_vec()).collect();
        let done = ids()
            .try_for_each(|(id, (_, data))| put(PICTURE, id, data))
            .and_then(|()| put(GROUP, FIRST, &super::directory(pictures, numbers)));
        // SAFETY: the update began above and ends once.
        unsafe { EndUpdateResourceW(update, done.is_err()) }?;
        Ok(done?)
    }
}

/// The icon file of the game in `dir`, when it has one.
pub(crate) fn of(project: &kuroko_project::Project, dir: &Path) -> Option<PathBuf> {
    let icon = project.manifest.icon.as_deref()?;
    let file = project.asset(kuroko_project::AssetKind::Ui, icon)?;
    Some(dir.join(file)).filter(|path| fs::exists(path).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Half red and half clear, and twice as wide as high.
    fn icon(folder: &Path) -> Icon {
        let picture = RgbaImage::from_fn(400, 200, |x, _| match x {
            0..200 => Rgba([250, 40, 40, 255]),
            _ => Rgba([0, 0, 255, 0]),
        });
        let path = folder.join("icon.png");
        picture.save(&path).unwrap();
        Icon::read(&path).unwrap()
    }

    #[test]
    fn it_is_made_square_and_keeps_its_colors() {
        let folder = tempfile::tempdir().unwrap();
        let small = icon(folder.path()).sized(64);
        assert_eq!(small.get_pixel(10, 32).0, [250, 40, 40, 255]);
        assert_eq!(small.get_pixel(50, 32).0[3], 0);
        assert_eq!(small.get_pixel(10, 4).0[3], 0);
        // What is clear has a color too, and it must not show at the edge.
        for x in 0..64 {
            let [_, _, blue, alpha] = small.get_pixel(x, 32).0;
            assert!(alpha < 8 || blue < 60, "{x}: {blue} at {alpha}");
        }
    }

    #[test]
    fn macos_and_the_web_get_their_files() {
        let folder = tempfile::tempdir().unwrap();
        let icon = icon(folder.path());
        let icns = folder.path().join("AppIcon.icns");
        icon.write_icns(&icns).unwrap();
        let file = fs::read(icns).unwrap();
        let size = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((&file[..4], size(4)), (&b"icns"[..], file.len()));
        let mut at = 8;
        for (name, side) in MACOS_SIZES {
            assert_eq!(&file[at..at + 4], name);
            let picture = image::load_from_memory(&file[at + 8..at + size(at + 4)]).unwrap();
            assert_eq!((picture.width(), picture.height()), (side, side));
            at += size(at + 4);
        }
        assert_eq!(at, file.len());

        for (side, path) in icon.write_web(folder.path()).unwrap() {
            let picture = image::open(folder.path().join(path)).unwrap();
            assert_eq!(picture.width(), side);
        }
    }

    #[test]
    fn windows_gets_a_file_and_a_program_with_it() {
        let folder = tempfile::tempdir().unwrap();
        let (ico, program) = (folder.path().join("icon.ico"), folder.path().join("a.exe"));
        fs::copy(std::env::current_exe().unwrap(), &program).unwrap();
        icon(folder.path()).write_windows(&ico, &program).unwrap();
        let file = fs::read(ico).unwrap();
        assert_eq!(file[..6], [0, 0, 1, 0, 8, 0]);
        // Every picture is where the directory says, the last one a PNG.
        let mut next = 6 + 16 * 8;
        for entry in file[6..next].as_chunks::<16>().0 {
            let number = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap());
            assert_eq!(number(12) as usize, next);
            next += number(8) as usize;
        }
        assert_eq!(next, file.len());
        let large = &file[file.len() - icon(folder.path()).png(256).unwrap().len()..];
        assert_eq!(image::load_from_memory(large).unwrap().width(), 256);
        if cfg!(windows) {
            let program = fs::read(program).unwrap();
            assert!(program.windows(large.len()).any(|bytes| bytes == large));
        }
    }
}
