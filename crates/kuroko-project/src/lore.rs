//! `world/*.md`: the lorebook, for writers and agents.

use kuroko_script::Diagnostic;
use serde::{Deserialize, Serialize};

use crate::data::{DataFile, split_frontmatter};

/// One lorebook page.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoreEntry {
    /// Project-relative path.
    pub file: String,
    /// The page's title: its frontmatter's, its first heading, or its file name.
    pub title: String,
    /// Topics.
    pub tags: Vec<String>,
    /// Words that make the page relevant.
    pub keywords: Vec<String>,
    /// The Markdown body.
    pub body: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Header {
    title: Option<String>,
    tags: Vec<String>,
    keywords: Vec<String>,
}

pub(crate) fn parse_lore(path: &str, text: String, diagnostics: &mut Vec<Diagnostic>) -> LoreEntry {
    let (header, body) = split_frontmatter(&text);
    let body = body.trim().to_owned();
    let header = match header.filter(|header| !header.trim().is_empty()) {
        None => Header::default(),
        Some(header) => {
            // Lines keep their numbers in the file: one fence precedes them.
            let located = DataFile::new(path, format!("\n{header}"));
            located.yaml().unwrap_or_else(|diagnostic| {
                diagnostics.push(diagnostic);
                Header::default()
            })
        }
    };
    let heading = body
        .lines()
        .find_map(|line| line.strip_prefix("# "))
        .map(str::trim);
    let stem = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md");
    LoreEntry {
        file: path.to_owned(),
        title: header
            .title
            .or(heading.map(str::to_owned))
            .unwrap_or_else(|| stem.to_owned()),
        tags: header.tags,
        keywords: header.keywords,
        body,
    }
}
