//! The files of a game, some of them in the place of others.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::{ARCHIVE, Archive, Pack, address, archive::stamp, damaged, sha256};

/// Where a file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// A file of its own.
    Loose(PathBuf),
    /// In an archive, by this name.
    Packed(PathBuf, String),
}

/// One folder with files of a game.
#[derive(Debug, Clone)]
pub struct Layer {
    root: PathBuf,
    /// The names of the files that have another one here than in the project.
    stored: BTreeMap<String, String>,
    archive: Option<Archive>,
    /// The files it has. A project's folder has what is in it.
    has: Option<BTreeSet<String>>,
    /// The SHA-256 of loose files that somebody signed.
    signed: BTreeMap<String, String>,
}

impl Layer {
    /// The folder of a project, in which every file is by its own name.
    pub fn folder(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            stored: BTreeMap::new(),
            archive: None,
            has: None,
            signed: BTreeMap::new(),
        }
    }

    /// The game's folder in an export. `stored` has the files whose names are
    /// others there.
    pub fn exported(
        root: impl Into<PathBuf>,
        stored: BTreeMap<String, String>,
    ) -> io::Result<Self> {
        let root = root.into();
        let archive = root.join(ARCHIVE);
        let archive = archive.is_file().then(|| Archive::open(archive));
        Ok(Self {
            archive: archive.transpose()?,
            stored,
            ..Self::folder(root)
        })
    }

    /// What `pack` brings: the files `has`, some of them `stored` by another
    /// name.
    pub fn pack(pack: &Pack, has: BTreeSet<String>, stored: BTreeMap<String, String>) -> Self {
        let signed = pack.info.files.iter();
        let signed = signed.map(|(name, stamp)| (name.clone(), stamp.sha256.clone()));
        Self {
            root: pack.folder.clone(),
            stored,
            archive: pack.archive.clone(),
            has: Some(has),
            signed: signed.collect(),
        }
    }

    fn stored<'a>(&'a self, path: &'a str) -> &'a str {
        self.stored.get(path).map_or(path, String::as_str)
    }

    fn place(&self, path: &str) -> Option<Place> {
        if self.has.as_ref().is_some_and(|has| !has.contains(path)) {
            return None;
        }
        let name = self.stored(path);
        Some(match &self.archive {
            Some(archive) if archive.has(name) => {
                Place::Packed(archive.path().to_owned(), name.to_owned())
            }
            _ => Place::Loose(self.root.join(name)),
        })
    }

    fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        let name = self.stored(path);
        if let Some(archive) = self.archive.as_ref().filter(|archive| archive.has(name)) {
            return archive.read(name);
        }
        let bytes = fs::read(self.root.join(name))?;
        match self.signed.get(name) {
            Some(signed) if *signed != sha256(&bytes) => {
                Err(damaged(format!("`{name}` is not what its author signed")))
            }
            _ => Ok(bytes),
        }
    }

    fn sha256(&self, path: &str) -> io::Result<String> {
        let name = self.stored(path);
        let packed = self.archive.as_ref().and_then(|all| all.sha256(name));
        match packed {
            Some(known) => Ok(known.to_owned()),
            None => Ok(stamp(&self.root.join(name))?.1),
        }
    }
}

/// The files of a game, by the paths its project knows them by.
#[derive(Debug, Clone)]
pub struct GameFiles {
    /// From the ground up.
    layers: Vec<Layer>,
}

impl GameFiles {
    /// The files of one folder.
    pub fn new(ground: Layer) -> Self {
        Self {
            layers: vec![ground],
        }
    }

    /// Lays `layer` over the others: what it has is taken from it.
    pub fn lay(&mut self, layer: Layer) {
        self.layers.push(layer);
    }

    /// The folder of the game itself.
    pub fn root(&self) -> &Path {
        &self.layers[0].root
    }

    /// The topmost layer that has `path`. The ground is asked for anything.
    fn layer(&self, path: &str) -> &Layer {
        let mut layers = self.layers.iter().rev();
        layers
            .find(|layer| layer.place(path).is_some())
            .unwrap_or(&self.layers[0])
    }

    /// Where the file `path` is, or would be.
    pub fn place(&self, path: &str) -> Place {
        let layer = self.layer(path);
        let place = layer.place(path);
        place.unwrap_or_else(|| Place::Loose(layer.root.join(path)))
    }

    /// The content of the file `path`.
    pub fn read(&self, path: &str) -> io::Result<Vec<u8>> {
        self.layer(path).read(path)
    }

    /// The SHA-256 of the file `path`.
    pub fn sha256(&self, path: &str) -> io::Result<String> {
        self.layer(path).sha256(path)
    }

    /// What [`read`](crate::read) takes for the file `path`: its `file:` URL
    /// where it lies loose, which interfaces know as well, or that of its
    /// archive with its name after a `#`.
    pub fn address(&self, path: &str) -> String {
        match self.place(path) {
            Place::Loose(file) => address::url(&file),
            Place::Packed(archive, name) => address::packed(&archive, &name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_comes_from_the_topmost_layer_that_has_it() {
        let folder = tempfile::tempdir().expect("a folder");
        let put = |path: &str, content: &str| {
            let path = folder.path().join(path);
            fs::create_dir_all(path.parent().expect("a folder")).expect("made");
            fs::write(&path, content).expect("written");
            path
        };
        put("game/assets/a.png", "a");
        put("game/assets/b.webp", "b, smaller");
        let packed = BTreeMap::from([("assets/c.png".to_owned(), put("c", "c"))]);
        Archive::write(&folder.path().join("game").join(ARCHIVE), &packed).expect("written");
        let stored = BTreeMap::from([("assets/b.png".to_owned(), "assets/b.webp".to_owned())]);
        let ground = Layer::exported(folder.path().join("game"), stored).expect("a layer");
        let mut files = GameFiles::new(ground);
        let text = |files: &GameFiles, path: &str| {
            let bytes = files.read(path).map_err(|error| error.kind());
            bytes.map(|bytes| String::from_utf8(bytes).expect("text"))
        };
        assert_eq!(text(&files, "assets/a.png"), Ok("a".to_owned()));
        assert_eq!(text(&files, "assets/b.png"), Ok("b, smaller".to_owned()));
        assert_eq!(text(&files, "assets/c.png"), Ok("c".to_owned()));
        assert_eq!(
            text(&files, "assets/d.png"),
            Err(io::ErrorKind::NotFound),
            "it is nowhere"
        );
        // What an address says is read the same.
        let mut archives = Vec::new();
        for path in ["assets/a.png", "assets/b.png", "assets/c.png"] {
            let read = crate::read(&files.address(path), None, &mut archives);
            assert_eq!(read.expect("it"), files.read(path).expect("it"), "{path}");
            assert_eq!(
                files.sha256(path).expect("it"),
                sha256(&files.read(path).expect("it"))
            );
        }

        put("over/assets/a.png", "A");
        files.lay(Layer {
            has: Some(BTreeSet::from(["assets/a.png".to_owned()])),
            ..Layer::folder(folder.path().join("over"))
        });
        assert_eq!(text(&files, "assets/a.png"), Ok("A".to_owned()));
        assert_eq!(text(&files, "assets/c.png"), Ok("c".to_owned()));
        assert_eq!(files.root(), folder.path().join("game"));
    }
}
