//! `kuroko init`.

use std::fs;
use std::path::Path;

use anyhow::Context as _;
use kuroko_project::MANIFEST_FILE;
use serde::Serialize;
use serde_json::Value;

use crate::files;
use crate::output::{Outcome, Output};

/// The starter game, file by file.
const STARTER: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/starter.rs"));

#[derive(Serialize)]
struct Created {
    ok: bool,
    dir: String,
    id: String,
    title: String,
    files: Vec<&'static str>,
}

pub(crate) fn run(
    output: &Output,
    dir: &Path,
    title: Option<String>,
    id: Option<String>,
) -> anyhow::Result<Outcome> {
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
        files: STARTER.iter().map(|(name, _)| *name).collect(),
    };
    for (name, content) in STARTER {
        if *name == MANIFEST_FILE {
            let manifest = manifest(content, title.as_deref(), &mut created)?;
            files::write(&dir.join(name), manifest)?;
        } else {
            files::write(&dir.join(name), content)?;
        }
    }
    output.result(&created, |created| {
        format!(
            "Created {} in {}\n\n  kuroko check {dir}\n  kuroko playtest {dir}\n  kuroko export {dir} --target web --out dist",
            created.title,
            created.dir,
            dir = created.dir,
        )
    })?;
    Ok(Outcome::Clean)
}

/// The starter's manifest with the new game's id and title, its layout kept.
fn manifest(starter: &[u8], title: Option<&str>, created: &mut Created) -> anyhow::Result<String> {
    let text = std::str::from_utf8(starter).context("the starter's manifest is not text")?;
    let value: Value = serde_json::from_str(text).context("the starter's manifest is not JSON")?;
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
