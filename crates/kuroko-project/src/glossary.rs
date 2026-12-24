//! `glossary/*.md`: words of the story that players can look up.

use kuroko_script::{
    Code, Diagnostic, Shorthands, Span,
    ast::{Inline, InlineKind},
    diagnostic::did_you_mean,
    parse_text_with,
};
use serde::{Deserialize, Serialize};

use crate::{
    data::{DataFile, split_frontmatter},
    project::Project,
};

pub(crate) const GLOSSARY: &str = "glossary/";

/// An entry of the glossary, which `{term:<key>|<words>}` leads to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GlossaryEntry {
    /// The name of its file: what scripts write.
    pub key: String,
    /// Project-relative path.
    pub file: String,
    /// What the glossary calls it: its frontmatter's `title`, its first
    /// heading, or its key.
    pub title: String,
    /// What it says: paragraphs with a blank line between them, with the tags
    /// that a line can have.
    pub text: String,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields, default)]
struct Header {
    title: Option<String>,
}

impl GlossaryEntry {
    pub(crate) fn read(path: &str, text: &str, diagnostics: &mut Vec<Diagnostic>) -> Self {
        let (header, body) = split_frontmatter(text);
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
        let mut body = body.trim().replace("\r\n", "\n");
        let mut heading = None;
        if let Some(rest) = body.strip_prefix("# ") {
            let (first, rest) = rest.split_once('\n').unwrap_or((rest, ""));
            heading = Some(first.trim().to_owned());
            body = rest.trim().to_owned();
        }
        let key = path.strip_prefix(GLOSSARY).unwrap_or(path);
        let key = key.strip_suffix(".md").unwrap_or(key).to_owned();
        Self {
            file: path.to_owned(),
            title: header
                .title
                .or(heading)
                .filter(|title| !title.is_empty())
                .unwrap_or_else(|| key.clone()),
            text: body,
            key,
        }
    }

    /// The paragraphs of `text`, the text of an entry in some language. The ones
    /// that cannot be read are left out.
    pub fn paragraphs(text: &str, shorthands: &Shorthands) -> Vec<Vec<Inline>> {
        let paragraphs = blocks(text).filter_map(|text| parse_text_with(text, shorthands).ok());
        paragraphs.collect()
    }
}

fn blocks(text: &str) -> impl Iterator<Item = &str> {
    text.split("\n\n")
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

impl Project {
    /// The entry of the glossary that scripts call `key`.
    pub fn term(&self, key: &str) -> Option<&GlossaryEntry> {
        self.glossary.iter().find(|entry| entry.key == key)
    }

    /// What is wrong with `text`, what an entry says: a message each, and how to
    /// fix it.
    pub(crate) fn wrong_in_entry(&self, text: &str) -> Vec<(Code, String, Option<String>)> {
        let mut found = Vec::new();
        for paragraph in blocks(text) {
            let words = match parse_text_with(paragraph, &self.shorthands) {
                Ok(words) => words,
                Err(problems) => {
                    let problems = problems.into_iter();
                    found.extend(problems.map(|p| (Code::Syntax, p.message, p.help)));
                    continue;
                }
            };
            for (_, message, help) in self.unknown_names(&words) {
                found.push((Code::UnknownReference, message, help));
            }
            each(&words, &mut |inline| match &inline.kind {
                InlineKind::Pause(_) | InlineKind::NoWait | InlineKind::Do(_) => {
                    let message = "an entry is read at once: it has no pauses and no staging";
                    found.push((Code::Syntax, message.to_owned(), None));
                }
                InlineKind::Var(path) if self.manifest.variable_type(path).is_none() => {
                    let message = format!("undeclared variable `{path}`");
                    found.push((Code::Variable, message, None));
                }
                _ => {}
            });
        }
        found
    }

    /// The fonts and the entries of the glossary that `text` names and the
    /// project does not have, each with what is wrong and how to fix it.
    pub(crate) fn unknown_names(&self, text: &[Inline]) -> Vec<(Span, String, Option<String>)> {
        let mut found = Vec::new();
        let hint = |close: Option<&str>, add: String| match close {
            Some(close) => Some(format!("did you mean `{close}`?")),
            None => Some(add),
        };
        each(text, &mut |inline| match &inline.kind {
            InlineKind::Font(name, _) => {
                let fonts = &self.theme.typography.fonts;
                if !fonts.contains_key(name) {
                    let close = did_you_mean(name, fonts.keys().map(String::as_str));
                    let add = "name it under `typography.fonts` in theme.json".to_owned();
                    let message = format!("the theme has no font `{name}`");
                    found.push((*inline.span, message, hint(close, add)));
                }
            }
            InlineKind::Term { key, .. } if self.term(key).is_none() => {
                let known = self.glossary.iter().map(|entry| entry.key.as_str());
                let add = format!("add {GLOSSARY}{key}.md");
                let message = format!("the glossary has no entry `{key}`");
                found.push((*inline.span, message, hint(did_you_mean(key, known), add)));
            }
            _ => {}
        });
        found
    }
}

/// Calls `visit` with everything in `text`, also what is inside of tags.
pub(crate) fn each<'a>(text: &'a [Inline], visit: &mut dyn FnMut(&'a Inline)) {
    for inline in text {
        visit(inline);
        each(inline.kind.children().unwrap_or_default(), visit);
    }
}
