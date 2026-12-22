//! What a command prints.

use kuroko_script::{Diagnostic, Severity, Span};
use serde::Serialize;

/// How a command ended when it did its work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Nothing is wrong.
    Clean,
    /// The game has a problem.
    Problems,
}

impl Outcome {
    pub(crate) fn of(clean: bool) -> Self {
        if clean { Self::Clean } else { Self::Problems }
    }
}

/// Prints for a person or for a program.
pub(crate) struct Output {
    json: bool,
}

impl Output {
    pub(crate) fn new(json: bool) -> Self {
        Self { json }
    }

    /// The command's result: `value` as JSON, or the lines of `human`.
    pub(crate) fn result<T: Serialize>(
        &self,
        value: &T,
        human: impl FnOnce(&T) -> String,
    ) -> anyhow::Result<()> {
        if self.json {
            println!("{}", serde_json::to_string_pretty(value)?);
        } else {
            println!("{}", human(value).trim_end());
        }
        Ok(())
    }

    /// What takes a while. A program does not hear it.
    pub(crate) fn step(&self, text: &str) {
        if !self.json {
            eprintln!("{text}");
        }
    }

    /// Why the command could not do its work.
    pub(crate) fn error(&self, error: &anyhow::Error) {
        if self.json {
            let value = serde_json::json!({ "ok": false, "error": format!("{error:#}") });
            println!("{value:#}");
        } else {
            eprintln!("error: {error:#}");
        }
    }
}

/// A diagnostic of a game's scripts and data, or of its own screens.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Finding {
    pub(crate) code: String,
    pub(crate) severity: Severity,
    pub(crate) message: String,
    /// Relative to the game's folder, with forward slashes.
    pub(crate) file: String,
    pub(crate) line: u32,
    pub(crate) col: u32,
    /// Byte range in the file, for scripts and data.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) span: Option<Span>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) help: Option<String>,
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
    pub(crate) fn is_error(&self) -> bool {
        self.severity == Severity::Error
    }

    fn line(&self) -> String {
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

/// One line per finding, and their count.
pub(crate) fn findings(findings: &[Finding]) -> String {
    let errors = findings.iter().filter(|finding| finding.is_error()).count();
    let mut text = String::new();
    for finding in findings {
        text.push_str(&finding.line());
        text.push('\n');
    }
    let count = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let warnings = findings.len() - errors;
    text.push_str(&format!(
        "{}, {}",
        count(errors, "error"),
        count(warnings, "warning")
    ));
    text
}
