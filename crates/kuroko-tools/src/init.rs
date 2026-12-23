//! Starting a game from a template.

use std::fs;
use std::path::Path;

use anyhow::Context as _;
use kuroko_project::MANIFEST_FILE;
use serde::Serialize;
use serde_json::Value;

use crate::files;

/// What a new game begins with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Template {
    /// A short, finished story that shows what a game can do.
    #[default]
    Starter,
    /// One scene with a line and an ending, and nothing else.
    Empty,
}

/// A template, file by file.
type Files = &'static [(&'static str, &'static [u8])];

impl Template {
    fn files(self) -> Files {
        const STARTER: Files = include!(concat!(env!("OUT_DIR"), "/starter.rs"));
        const EMPTY: Files = include!(concat!(env!("OUT_DIR"), "/empty.rs"));
        match self {
            Self::Starter => STARTER,
            Self::Empty => EMPTY,
        }
    }
}

/// A game that was started.
#[derive(Debug, Clone, Serialize)]
pub struct Created {
    /// Always, for one that was.
    pub ok: bool,
    /// Its folder.
    pub dir: String,
    /// Its reverse-DNS id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// What it was given.
    pub files: Vec<&'static str>,
}

/// Starts a game from `template` in `dir`, a new or empty folder.
pub fn run(
    dir: &Path,
    template: Template,
    title: Option<String>,
    id: Option<String>,
) -> anyhow::Result<Created> {
    let taken = fs::read_dir(dir).is_ok_and(|mut entries| entries.next().is_some());
    if taken {
        anyhow::bail!("`{}` is not empty", dir.display());
    }
    let id = match id {
        Some(id) => id,
        None => default_id(dir)?,
    };
    let mut created = Created {
        ok: true,
        dir: files::slashes(dir),
        id,
        title: String::new(),
        files: template.files().iter().map(|(name, _)| *name).collect(),
    };
    for (name, content) in template.files() {
        if *name == MANIFEST_FILE {
            let manifest = manifest(content, title.as_deref(), &mut created)?;
            files::write(&dir.join(name), manifest)?;
        } else {
            files::write(&dir.join(name), content)?;
        }
    }
    Ok(created)
}

/// The template's manifest with the new game's id and title, its layout kept.
fn manifest(template: &[u8], title: Option<&str>, created: &mut Created) -> anyhow::Result<String> {
    let text = std::str::from_utf8(template).context("the template's manifest is not text")?;
    let value: Value = serde_json::from_str(text).context("the template's manifest is not JSON")?;
    let field = |key: &str| value[key].as_str().unwrap_or_default().to_owned();
    let set = |text: String, key: &str, from: &str, to: &str| {
        let line = |value: &str| format!("\"{key}\": {}", Value::from(value));
        text.replacen(&line(from), &line(to), 1)
    };
    let old = field("title");
    created.title = title.map_or_else(|| old.clone(), str::to_owned);
    let text = set(text.to_owned(), "id", &field("id"), &created.id);
    Ok(set(text, "title", &old, &created.title))
}

/// An id from the folder's name: two games must not share their saves.
fn default_id(dir: &Path) -> anyhow::Result<String> {
    let full = std::path::absolute(dir)?;
    let name = full
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase());
    let name: String = name
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let name = name.trim_matches('-');
    let name = if name.is_empty() { "game" } else { name };
    let name = match name.starts_with(|c: char| c.is_ascii_digit()) {
        true => format!("game-{name}"),
        false => name.to_owned(),
    };
    Ok(format!("com.example.{name}"))
}
