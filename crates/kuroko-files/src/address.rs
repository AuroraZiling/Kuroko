//! Addresses of files, as text that goes through an interface.

use std::fmt::Write as _;
use std::io;
use std::path::{Path, PathBuf};

use crate::Archive;

/// The `file:` URL of `path`.
pub fn url(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut url = String::from("file://");
    if !path.starts_with('/') {
        url.push('/');
    }
    encode(&path, &mut url);
    url
}

/// The address of the file `name` in the archive at `archive`: its URL, and
/// the name after a `#`.
pub(crate) fn packed(archive: &Path, name: &str) -> String {
    let mut address = url(archive);
    address.push('#');
    encode(name, &mut address);
    address
}

fn encode(path: &str, url: &mut String) {
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'.' | b'_' | b'~' => {
                url.push(char::from(byte));
            }
            _ => _ = write!(url, "%{byte:02X}"),
        }
    }
}

fn decode(text: &str) -> String {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        let code = tail.get(..2).filter(|_| *first == b'%');
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        match code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                rest = &tail[2..];
            }
            None => {
                bytes.push(*first);
                rest = tail;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The file `address` names, and the name in it when that is an archive: a
/// `file:` URL, or a path in `root`.
fn locate(address: &str, root: Option<&Path>) -> (PathBuf, Option<String>) {
    let Some(address) = address.strip_prefix("file://") else {
        let path = root.map_or_else(|| address.into(), |root| root.join(address));
        return (path, None);
    };
    let (file, name) = match address.split_once('#') {
        Some((file, name)) => (file, Some(decode(name))),
        None => (address, None),
    };
    let path = decode(file);
    // `/C:/games` is `C:/games`, and `//server/games` stays as it is.
    let path = match path.as_bytes() {
        [b'/', _, b':', ..] => path[1..].into(),
        [b'/', ..] => path.into(),
        _ => format!("//{path}").into(),
    };
    (path, name)
}

/// Reads what `address` names: an address of
/// [`GameFiles::address`](crate::GameFiles::address), or a path in `root`.
/// `archives` keeps the archives that were opened for it.
pub fn read(
    address: &str,
    root: Option<&Path>,
    archives: &mut Vec<Archive>,
) -> io::Result<Vec<u8>> {
    let (file, name) = locate(address, root);
    let Some(name) = name else {
        return std::fs::read(file);
    };
    if let Some(open) = archives.iter().find(|open| open.path() == file) {
        return open.read(&name);
    }
    let archive = Archive::open(file)?;
    let bytes = archive.read(&name);
    archives.push(archive);
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_have_urls() {
        let url = |path: &str| url(Path::new(path));
        assert_eq!(url("/home/ai/my game"), "file:///home/ai/my%20game");
        assert_eq!(
            url("D:\\Games\\黒子"),
            "file:///D:/Games/%E9%BB%92%E5%AD%90"
        );
    }

    #[test]
    fn addresses_name_files() {
        let path = |address| locate(address, Some(Path::new("game")));
        let loose = |path: &str| (PathBuf::from(path), None);
        assert_eq!(
            path("file:///D:/my%20game/a.png"),
            loose("D:/my game/a.png")
        );
        assert_eq!(
            path("file:///home/a/%E5%87%9B.png"),
            loose("/home/a/凛.png")
        );
        assert_eq!(
            path("file://server/games/a.png"),
            loose("//server/games/a.png")
        );
        assert_eq!(path("file:///a/100%.png"), loose("/a/100%.png"));
        assert_eq!(
            path("assets/a.png"),
            (Path::new("game").join("assets/a.png"), None)
        );
        let address = packed(Path::new("/games/50% #1/assets.pack"), "assets/bg/#1.png");
        assert_eq!(
            path(&address),
            (
                PathBuf::from("/games/50% #1/assets.pack"),
                Some("assets/bg/#1.png".to_owned())
            )
        );
    }
}
