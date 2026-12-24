//! The stable diagnostics every Kuroko tool reports.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::span::{LineIndex, Span};

/// How serious a diagnostic is. Only errors fail `kuroko check`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// The project cannot be played as written.
    Error,
    /// The project plays, but something deserves attention.
    Warning,
}

/// Frozen v1 diagnostic codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Code {
    /// Syntax or parse error.
    #[serde(rename = "KRK-E001")]
    Syntax,
    /// Undeclared variable or type mismatch.
    #[serde(rename = "KRK-E002")]
    Variable,
    /// Invalid jump target.
    #[serde(rename = "KRK-E003")]
    JumpTarget,
    /// Unknown character or unregistered `@call` target.
    #[serde(rename = "KRK-E004")]
    UnknownReference,
    /// Non-interactive infinite loop detected during `playtest`.
    #[serde(rename = "KRK-E005")]
    InfiniteLoop,
    /// Unresolved asset (never fatal).
    #[serde(rename = "KRK-W001")]
    UnresolvedAsset,
    /// Unreachable label.
    #[serde(rename = "KRK-W002")]
    UnreachableLabel,
    /// Dead-end branch.
    #[serde(rename = "KRK-W003")]
    DeadEnd,
    /// Overly long single dialogue beat.
    #[serde(rename = "KRK-W004")]
    LongBeat,
    /// Missing or outdated translation.
    #[serde(rename = "KRK-W005")]
    Translation,
    /// A character's model that is not what the card says of it.
    #[serde(rename = "KRK-W006")]
    Model,
}

impl Code {
    /// The stable textual code, such as `KRK-E001`.
    pub fn as_str(self) -> &'static str {
        match self {
            Code::Syntax => "KRK-E001",
            Code::Variable => "KRK-E002",
            Code::JumpTarget => "KRK-E003",
            Code::UnknownReference => "KRK-E004",
            Code::InfiniteLoop => "KRK-E005",
            Code::UnresolvedAsset => "KRK-W001",
            Code::UnreachableLabel => "KRK-W002",
            Code::DeadEnd => "KRK-W003",
            Code::LongBeat => "KRK-W004",
            Code::Translation => "KRK-W005",
            Code::Model => "KRK-W006",
        }
    }

    /// The severity the code always has.
    pub fn severity(self) -> Severity {
        match self {
            Code::Syntax
            | Code::Variable
            | Code::JumpTarget
            | Code::UnknownReference
            | Code::InfiniteLoop => Severity::Error,
            Code::UnresolvedAsset
            | Code::UnreachableLabel
            | Code::DeadEnd
            | Code::LongBeat
            | Code::Translation
            | Code::Model => Severity::Warning,
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// One finding, located in a project file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    /// The stable code.
    pub code: Code,
    /// The code's severity, spelled out for consumers that do not know the code.
    pub severity: Severity,
    /// What is wrong, in one sentence.
    pub message: String,
    /// Project-relative path with forward slashes.
    pub file: String,
    /// 1-based line of the span's start.
    pub line: u32,
    /// 1-based column of the span's start, in Unicode scalar values.
    pub col: u32,
    /// Byte range in the file.
    pub span: Span,
    /// How to fix it, when there is something specific to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

impl Diagnostic {
    /// A diagnostic for `span` of `source`, the content of `file`.
    pub fn new(
        code: Code,
        file: &str,
        source: &str,
        index: &LineIndex,
        span: Span,
        message: impl Into<String>,
    ) -> Self {
        let (line, col) = index.line_col(source, span.start);
        Self {
            code,
            severity: code.severity(),
            message: message.into(),
            file: file.to_owned(),
            line,
            col,
            span,
            help: None,
        }
    }

    /// Adds a hint on how to fix it.
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// Whether the diagnostic is an error.
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let severity = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        write!(
            f,
            "{}:{}:{}: {severity}[{}]: {}",
            self.file, self.line, self.col, self.code, self.message
        )?;
        if let Some(help) = &self.help {
            write!(f, "\n  help: {help}")?;
        }
        Ok(())
    }
}

/// A problem found while scanning a fragment, before it is tied to a file.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    /// Where it is, in the fragment or in the file the fragment is from.
    pub span: Span,
    /// What is wrong, in one sentence.
    pub message: String,
    /// How to fix it, when there is something specific to say.
    pub help: Option<String>,
}

impl Problem {
    pub(crate) fn new(span: Span, message: impl Into<String>) -> Self {
        Self {
            span,
            message: message.into(),
            help: None,
        }
    }

    pub(crate) fn help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

/// The candidate closest to `name`, when it is close enough to be a typo.
pub fn did_you_mean<'a>(
    name: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    let limit = (name.chars().count() / 3).max(1);
    candidates
        .into_iter()
        .map(|candidate| (edit_distance(name, candidate), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min()
        .map(|(_, candidate)| candidate)
}

/// Edits between `a` and `b`: insertions, deletions, substitutions and
/// swaps of neighboring characters.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let substituted = rows[i - 1][j - 1] + usize::from(a[i - 1] != b[j - 1]);
            row[j] = substituted.min(row[j - 1] + 1).min(rows[i - 1][j] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                row[j] = row[j].min(rows[i - 2][j - 2] + 1);
            }
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_serialize_as_their_stable_names() {
        for code in [Code::Syntax, Code::InfiniteLoop, Code::LongBeat] {
            assert_eq!(serde_json::to_value(code).unwrap(), code.as_str());
        }
    }

    #[test]
    fn suggestions_only_for_typos() {
        assert_eq!(did_you_mean("shwo", ["hud", "show"]), Some("show"));
        assert_eq!(
            did_you_mean("dissolv", ["fade_black", "dissolve"]),
            Some("dissolve")
        );
        assert_eq!(did_you_mean("explode", ["fade_black", "dissolve"]), None);
    }
}
