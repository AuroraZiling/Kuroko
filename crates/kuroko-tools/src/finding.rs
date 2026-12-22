//! What is wrong with a game.

use kuroko_script::{Diagnostic, Severity, Span};
use serde::Serialize;

/// A diagnostic of a game's scripts and data, or of its own screens.
#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    /// Its stable name, such as `KRK-E003`.
    pub code: String,
    /// Whether it keeps the game from being played.
    pub severity: Severity,
    /// What is wrong.
    pub message: String,
    /// Relative to the game's folder, with forward slashes.
    pub file: String,
    /// From 1.
    pub line: u32,
    /// From 1, in characters.
    pub col: u32,
    /// Byte range in the file, for scripts and data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span: Option<Span>,
    /// How to put it right.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
}

impl From<&Diagnostic> for Finding {
    fn from(diagnostic: &Diagnostic) -> Self {
        Self {
            code: diagnostic.code.as_str().to_owned(),
            severity: diagnostic.severity,
            message: diagnostic.message.clone(),
            file: diagnostic.file.clone(),
            line: diagnostic.line,
            col: diagnostic.col,
            span: Some(diagnostic.span),
            help: diagnostic.help.clone(),
        }
    }
}

impl Finding {
    /// Whether it is an error.
    pub fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    /// The finding as compilers print theirs.
    pub fn line(&self) -> String {
        let severity = if self.is_error() { "error" } else { "warning" };
        let Self {
            file,
            line,
            col,
            code,
            message,
            ..
        } = self;
        let mut text = format!("{file}:{line}:{col}: {severity} {code}: {message}");
        if let Some(help) = &self.help {
            text.push_str(&format!("\n    {help}"));
        }
        text
    }
}
