//! Archives of folders, as players download them and installed games update
//! from them.

use std::{
    fs::{self, File},
    io::{self, Read as _, Seek, Write},
    path::Path,
};

use anyhow::{Context as _, bail};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::files;

/// Formats that hold compressed data: doing it again takes time and gains
/// nothing.
const COMPRESSED: &[&str] = &[
    "png", "jpg", "jpeg", "webp", "ogg", "mp3", "flac", "mp4", "webm", "mov", "woff", "woff2",
    "br", "gz", "pack", "nshpkg",
];

/// Writes the files of `folder` as a ZIP, below the folder `top` in it, if it
/// has a name.
pub fn zip(folder: &Path, top: &str, out: impl Write + Seek) -> anyhow::Result<()> {
    let mut zip = ZipWriter::new(out);
    for file in files::list(folder)? {
        let path = folder.join(&file);
        let size = fs::metadata(&path)?.len();
        let format = file.extension().and_then(|format| format.to_str());
        let method = match format.is_some_and(|format| COMPRESSED.contains(&format)) {
            true => CompressionMethod::Stored,
            false => CompressionMethod::Deflated,
        };
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .large_file(size > u32::MAX.into());
        zip.start_file(below(top, &file), options)?;
        io::copy(&mut File::open(&path)?, &mut zip)?;
    }
    zip.finish()?.flush()?;
    Ok(())
}

/// Writes the files of `folder` as a `.tar.gz`, below the folder `top` in it.
/// Programs may be run, wherever it is written: Windows does not know which
/// files those are.
pub fn tar_gz(folder: &Path, top: &str, out: impl Write) -> anyhow::Result<()> {
    let mut tar = tar::Builder::new(GzEncoder::new(out, Compression::default()));
    for file in files::list(folder)? {
        let mut content = File::open(folder.join(&file))?;
        let mut header = tar::Header::new_gnu();
        header.set_size(content.metadata()?.len());
        header.set_mode(if is_program(&mut content)? {
            0o755
        } else {
            0o644
        });
        header.set_mtime(0);
        header.set_uid(0);
        header.set_gid(0);
        tar.append_data(&mut header, below(top, &file), content)?;
    }
    tar.into_inner()?.finish()?.flush()?;
    Ok(())
}

fn below(top: &str, file: &Path) -> String {
    let file = files::slashes(file);
    match top.is_empty() {
        true => file,
        false => format!("{top}/{file}"),
    }
}

/// Whether the file is a program or a library of Linux, or a script.
fn is_program(file: &mut File) -> io::Result<bool> {
    let mut start = Vec::new();
    file.take(4).read_to_end(&mut start)?;
    file.rewind()?;
    Ok(start == b"\x7fELF" || start.starts_with(b"#!"))
}

/// Unpacks an archive into the folder `into`, which must not be there.
pub fn unpack(archive: &Path, into: &Path) -> anyhow::Result<()> {
    let trouble = || format!("cannot unpack `{}`", archive.display());
    let unpack = || -> anyhow::Result<()> {
        fs::create_dir_all(into)?;
        let file = File::open(archive)?;
        match name(archive) {
            name if name.ends_with(".zip") => ZipArchive::new(file)?.extract(into)?,
            name if name.ends_with(".tar.gz") => {
                tar::Archive::new(GzDecoder::new(file)).unpack(into)?;
            }
            _ => bail!("it is neither a `.zip` nor a `.tar.gz`"),
        }
        Ok(())
    };
    unpack().with_context(trouble)
}

/// The name of a file.
pub fn name(path: &Path) -> &str {
    let name = path.file_name().and_then(|name| name.to_str());
    name.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archives_have_the_files_of_a_folder() {
        let folder = tempfile::tempdir().expect("a folder");
        let game = folder.path().join("game");
        files::write(&game.join("a/b.txt"), "text").expect("written");
        files::write(&game.join("run"), "\x7fELF...").expect("written");
        for (archive, top) in [("a.zip", ""), ("b.zip", "Game"), ("c.tar.gz", "Game")] {
            let path = folder.path().join(archive);
            let out = File::create(&path).expect("a file");
            match archive.ends_with(".zip") {
                true => zip(&game, top, out),
                false => tar_gz(&game, top, out),
            }
            .expect("an archive");
            let into = folder.path().join(format!("{archive}.out"));
            unpack(&path, &into).expect("unpacked");
            let found = files::list(&into).expect("files");
            let found: Vec<_> = found.iter().map(|file| files::slashes(file)).collect();
            let expected = ["a/b.txt", "run"].map(|file| below(top, Path::new(file)));
            assert_eq!(found, expected, "{archive}");
        }
        let text = GzDecoder::new(File::open(folder.path().join("c.tar.gz")).expect("a file"));
        let mut tar = tar::Archive::new(text);
        let modes: Vec<_> = (tar.entries().expect("entries"))
            .map(|entry| entry.expect("one").header().mode().expect("a mode"))
            .collect();
        assert_eq!(modes, [0o644, 0o755]);
        assert!(unpack(&game.join("run"), &folder.path().join("x")).is_err());
    }
}
