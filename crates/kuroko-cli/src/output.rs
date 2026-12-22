//! What a command prints.

use kuroko_tools::Finding;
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
