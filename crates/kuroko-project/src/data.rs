//! Reading JSON and YAML files into located diagnostics.

use kuroko_script::{Code, Diagnostic, LineIndex, Span};
use serde::de::DeserializeOwned;

/// A structured data file, for locating what is wrong in it.
#[derive(Debug, Clone)]
pub(crate) struct DataFile {
    pub(crate) path: String,
    pub(crate) text: String,
    index: LineIndex,
}

impl DataFile {
    pub(crate) fn new(path: &str, text: String) -> Self {
        Self {
            path: path.to_owned(),
            index: LineIndex::new(&text),
            text,
        }
    }

    pub(crate) fn json<T: DeserializeOwned>(&self) -> Result<T, Diagnostic> {
        let text = self.text.strip_prefix('\u{feff}').unwrap_or(&self.text);
        serde_json::from_str(text).map_err(|error| {
            // The message repeats the position, which the diagnostic carries.
            let message = error.to_string();
            let message = message
                .split(" at line ")
                .next()
                .unwrap_or_default()
                .to_owned();
            self.at(error.line() as u32, error.column() as u32, message)
        })
    }

    pub(crate) fn yaml<T: DeserializeOwned>(&self) -> Result<T, Diagnostic> {
        serde_saphyr::from_str(&self.text).map_err(|error: serde_saphyr::Error| {
            let (line, column) = error
                .location()
                .map_or((1, 1), |at| (at.line() as u32, at.column() as u32));
            self.at(line, column, error.without_snippet().to_string())
        })
    }

    fn at(&self, line: u32, column: u32, message: String) -> Diagnostic {
        let start = self.index.offset(&self.text, line, column);
        let length = self.text[start..].chars().next().map_or(0, char::len_utf8);
        self.diagnostic(Code::Syntax, Span::new(start, start + length), message)
    }

    pub(crate) fn diagnostic(
        &self,
        code: Code,
        span: Span,
        message: impl Into<String>,
    ) -> Diagnostic {
        Diagnostic::new(code, &self.path, &self.text, &self.index, span, message)
    }

    /// A diagnostic at the first mention of `key`: a JSON or YAML mapping key
    /// when there is one, else the text itself, else the file's start.
    pub(crate) fn at_key(&self, code: Code, key: &str, message: impl Into<String>) -> Diagnostic {
        self.diagnostic(code, self.find_key(key), message)
    }

    pub(crate) fn find_key(&self, key: &str) -> Span {
        let quoted = format!("\"{key}\"");
        let is_key = |end: usize| self.text[end..].trim_start().starts_with(':');
        let mapped = self
            .text
            .match_indices(&quoted)
            .map(|(start, _)| Span::new(start, start + quoted.len()))
            .find(|span| is_key(span.end))
            .or_else(|| {
                self.text
                    .match_indices(key)
                    .map(|(start, _)| Span::new(start, start + key.len()))
                    .find(|span| {
                        let line = self.text[..span.start]
                            .rsplit('\n')
                            .next()
                            .unwrap_or_default();
                        line.trim().is_empty() && is_key(span.end)
                    })
            });
        mapped
            .or_else(|| {
                // As a whole value, before a part of another word.
                let start = self.text.find(&quoted)? + 1;
                Some(Span::new(start, start + key.len()))
            })
            .or_else(|| {
                self.text
                    .find(key)
                    .map(|start| Span::new(start, start + key.len()))
            })
            .unwrap_or_default()
    }

    /// Every mention of `key`, in quotes, in the lists and objects that are
    /// called `outer` in a JSON file.
    pub(crate) fn mentions(&self, outer: &str, key: &str) -> Vec<Span> {
        let (outer, quoted) = (format!("\"{outer}\""), format!("\"{key}\""));
        let mut found = Vec::new();
        for (start, _) in self.text.match_indices(&outer) {
            let start = start + outer.len();
            let mut depth = 0;
            let ends = |(_, c): &(usize, char)| {
                match c {
                    '[' | '{' => depth += 1,
                    ']' | '}' => depth -= 1,
                    ':' | ' ' | '\t' | '\r' | '\n' => return false,
                    _ => {}
                }
                depth <= 0
            };
            let end = (self.text[start..].char_indices().find(ends))
                .map_or(self.text.len(), |(length, _)| start + length);
            let inside = self.text[start..end].match_indices(&quoted);
            found.extend(inside.map(|(at, _)| {
                let at = start + at + 1;
                Span::new(at, at + key.len())
            }));
        }
        found
    }

    /// Where a YAML file says `value` under its first `key`: that place, or
    /// the key where the value is written in another way.
    pub(crate) fn value_at(&self, key: &str, value: &str) -> Span {
        let key = self.find_key(key);
        let own = &self.text[key.end..];
        // As far as the next key that is no deeper.
        let end = own.match_indices('\n').map(|(at, _)| at + 1);
        let end = end.into_iter().find(|at| {
            let next = own[*at..].chars().next();
            next.is_some_and(|c| !c.is_whitespace() && !matches!(c, '-' | '#'))
        });
        let own = &own[..end.unwrap_or(own.len())];
        let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '.');
        let alone = |at: &usize| {
            let after = &own[at + value.len()..];
            !own[..*at].ends_with(part) && !after.starts_with(part)
        };
        let found = own.match_indices(value).map(|(at, _)| at).find(alone);
        found.filter(|_| !value.is_empty()).map_or(key, |at| {
            let start = key.end + at;
            Span::new(start, start + value.len())
        })
    }

    /// The rest of the line from a 1-based position on.
    pub(crate) fn span_at(&self, line: u32, column: u32) -> Span {
        let start = self.index.offset(&self.text, line, column);
        let end = self.text[start..]
            .find('\n')
            .map_or(self.text.len(), |length| start + length);
        Span::new(start, end)
    }

    pub(crate) fn line_col(&self, span: Span) -> (u32, u32) {
        self.index.line_col(&self.text, span.start)
    }
}

/// Splits a Markdown file into its YAML header and body.
pub(crate) fn split_frontmatter(text: &str) -> (Option<&str>, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = text.strip_prefix("---").and_then(|rest| {
        rest.strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix('\n'))
    }) else {
        return (None, text);
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            return (Some(&rest[..offset]), &rest[offset + line.len()..]);
        }
        offset += line.len();
    }
    (None, text)
}
