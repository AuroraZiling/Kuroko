//! Where project files come from.

use std::collections::BTreeMap;

use thiserror::Error;

/// Why a project file could not be read.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SourceError {
    /// There is no such file.
    #[error("`{0}` does not exist")]
    NotFound(String),
    /// The file is not UTF-8 text.
    #[error("`{path}` is not UTF-8 text")]
    NotText {
        /// Project-relative path.
        path: String,
        /// 1-based line with the first thing that is not.
        line: u32,
    },
    /// The system refused.
    #[error("cannot read `{path}`: {message}")]
    Io {
        /// Project-relative path.
        path: String,
        /// The system's reason.
        message: String,
    },
}

/// The files of a project, named by project-relative paths with forward slashes.
pub trait ProjectSource {
    /// Every file, sorted.
    fn files(&self) -> Vec<String>;
    /// The content of a text file.
    fn read_text(&self, path: &str) -> Result<String, SourceError>;
}

/// A project held in memory.
#[derive(Debug, Clone, Default)]
pub struct MemorySource {
    text: BTreeMap<String, String>,
    assets: Vec<String>,
}

impl MemorySource {
    /// An empty project.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces a text file.
    pub fn with(mut self, path: impl Into<String>, content: impl Into<String>) -> Self {
        self.text.insert(path.into(), content.into());
        self
    }

    /// Adds a binary asset, of which only the existence matters here.
    pub fn with_asset(mut self, path: impl Into<String>) -> Self {
        self.assets.push(path.into());
        self
    }
}

impl ProjectSource for MemorySource {
    fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = self
            .text
            .keys()
            .chain(&self.assets)
            .map(ToOwned::to_owned)
            .collect();
        files.sort();
        files.dedup();
        files
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        self.text
            .get(path)
            .cloned()
            .ok_or_else(|| SourceError::NotFound(path.to_owned()))
    }
}

/// A project in a directory on disk.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct DirSource {
    root: std::path::PathBuf,
    files: Vec<String>,
}

#[cfg(not(target_arch = "wasm32"))]
impl DirSource {
    /// Lists the project in `root`. Hidden directories and the generated or
    /// vendored ones (`node_modules`, `target`, `dist`, `out`) are left out.
    pub fn new(root: impl Into<std::path::PathBuf>) -> Result<Self, SourceError> {
        let root = root.into();
        let mut files = Vec::new();
        let mut pending = vec![(root.clone(), String::new())];
        while let Some((dir, prefix)) = pending.pop() {
            let io = |error: std::io::Error| SourceError::Io {
                path: if prefix.is_empty() {
                    dir.display().to_string()
                } else {
                    prefix.clone()
                },
                message: error.to_string(),
            };
            for entry in std::fs::read_dir(&dir).map_err(io)? {
                let entry = entry.map_err(io)?;
                // Asset keys are UTF-8, so a file with another name cannot be referred to.
                let Ok(name) = entry.file_name().into_string() else {
                    continue;
                };
                if name.starts_with('.') {
                    continue;
                }
                let path = format!("{prefix}{name}");
                if entry.file_type().map_err(io)?.is_dir() {
                    let generated = ["node_modules", "target", "dist", "out"];
                    if !(prefix.is_empty() && generated.contains(&name.as_str())) {
                        pending.push((entry.path(), format!("{path}/")));
                    }
                } else {
                    files.push(path);
                }
            }
        }
        files.sort();
        Ok(Self { root, files })
    }

    /// The project's directory.
    pub fn root(&self) -> &std::path::Path {
        &self.root
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ProjectSource for DirSource {
    fn files(&self) -> Vec<String> {
        self.files.clone()
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        read_text(&self.root.join(path), path)
    }
}

/// Reads the text at `path`, which its project calls `name`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_text(path: &std::path::Path, name: &str) -> Result<String, SourceError> {
    let name = name.to_owned();
    let bytes = std::fs::read(path).map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => SourceError::NotFound(name.clone()),
        _ => SourceError::Io {
            path: name.clone(),
            message: error.to_string(),
        },
    })?;
    text_of(bytes, &name)
}

/// The text that `bytes` are, the content of what its project calls `name`.
#[cfg(not(target_arch = "wasm32"))]
pub fn text_of(bytes: Vec<u8>, name: &str) -> Result<String, SourceError> {
    String::from_utf8(bytes).map_err(|error| {
        let text = &error.as_bytes()[..error.utf8_error().valid_up_to()];
        SourceError::NotText {
            path: name.to_owned(),
            line: text.iter().filter(|byte| **byte == b'\n').count() as u32 + 1,
        }
    })
}
