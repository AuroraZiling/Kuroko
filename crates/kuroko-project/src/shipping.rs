//! What `kuroko.json` says about shipping the game: its files in an export,
//! and where newer versions of it come from.

use kuroko_script::{Code, Diagnostic};
use serde::{Deserialize, Serialize};

use crate::data::DataFile;

/// What an export makes of the game's files. The files of the project stay as
/// they are.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ExportSettings {
    /// Assets that go along though no script names them: paths from the
    /// project's folder, in which `*` stands for anything.
    pub keep: Vec<String>,
    /// Keeps PNG pictures as WebP without loss, where that is smaller.
    pub webp: bool,
    /// Puts the assets of a program into one file.
    pub pack: bool,
}

impl ExportSettings {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the file goes along even when nothing names it.
    pub fn keeps(&self, file: &str) -> bool {
        self.keep.iter().any(|pattern| matches(pattern, file))
    }

    pub(crate) fn validate(&self, file: &DataFile, diagnostics: &mut Vec<Diagnostic>) {
        for pattern in self.keep.iter().filter(|at| !at.starts_with("assets/")) {
            let message = format!("`{pattern}` is not in `assets/`");
            diagnostics.push(file.at_key(Code::Syntax, "keep", message));
        }
    }
}

/// Where newer versions of the game come from, and whose signature they and
/// its packs have.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct UpdateSettings {
    /// The public key, as `kuroko keys` writes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub public_key: Option<String>,
    /// `owner/repository` on GitHub, whose releases have the versions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github: Option<String>,
    /// The address of `latest.json` on a host of the author's own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

impl UpdateSettings {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether players look for newer versions.
    pub fn has_source(&self) -> bool {
        self.github.is_some() || self.url.is_some()
    }

    pub(crate) fn validate(
        &self,
        version: &str,
        file: &DataFile,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let mut report = |key: &str, message: &str| {
            diagnostics.push(file.at_key(Code::Syntax, key, message.to_owned()));
        };
        if !self.is_empty() && semver::Version::parse(version).is_err() {
            let message = "a game with updates or packs has a version of three numbers, such as \
                           `1.2.0`, or nobody could tell which one is newer";
            report("version", message);
        }
        if self.has_source() && self.public_key.is_none() {
            let message = "updates need a `public_key`, or whoever has the host decides what \
                           players run; `kuroko keys` makes one";
            report("updates", message);
        }
        if self.public_key.as_deref().is_some_and(|key| !is_key(key)) {
            report("public_key", "this is no key that `kuroko keys` made");
        }
        if self.github.is_some() && self.url.is_some() {
            report("url", "updates come from `github` or from `url`, not both");
        }
        if self
            .github
            .as_deref()
            .is_some_and(|name| !is_repository(name))
        {
            report("github", "write the repository as `owner/repository`");
        }
        if self.url.as_deref().is_some_and(|url| !is_secure(url)) {
            report("url", "updates come over `https://`");
        }
    }
}

/// Whether `pattern` is `path`, with anything in the place of each `*`.
pub(crate) fn matches(pattern: &str, path: &str) -> bool {
    let Some((first, rest)) = pattern.split_once('*') else {
        return pattern == path;
    };
    let Some(mut path) = path.strip_prefix(first) else {
        return false;
    };
    let mut parts = rest.split('*').peekable();
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return path.ends_with(part);
        }
        match path.find(part) {
            Some(at) => path = &path[at + part.len()..],
            None => return false,
        }
    }
    true
}

/// 32 bytes in base64.
fn is_key(key: &str) -> bool {
    let key = key.trim();
    let digit = |c: char| c.is_ascii_alphanumeric() || c == '+' || c == '/';
    key.len() == 44 && key.ends_with('=') && key[..43].chars().all(digit)
}

fn is_repository(name: &str) -> bool {
    let parts: Vec<_> = name.split('/').collect();
    let part = |part: &&str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    parts.len() == 2 && parts.iter().all(part)
}

/// HTTPS, or HTTP to this computer, to try updates out.
fn is_secure(url: &str) -> bool {
    let local = url.strip_prefix("http://").is_some_and(|rest| {
        let host = rest.split(['/', ':']).next();
        matches!(host, Some("127.0.0.1" | "localhost"))
    });
    local || url.starts_with("https://")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_star_is_anything() {
        for (pattern, path, expected) in [
            ("assets/bg/a.png", "assets/bg/a.png", true),
            ("assets/bg/a.png", "assets/bg/a.png.bak", false),
            ("assets/cg/*", "assets/cg/summer/beach.png", true),
            ("assets/cg/*", "assets/bg/beach.png", false),
            ("assets/*/end_*.png", "assets/cg/end_1.png", true),
            ("assets/*/end_*.png", "assets/cg/end_1.webp", false),
            ("assets/*.png*", "assets/a.png", true),
            ("*", "assets/a.png", true),
        ] {
            assert_eq!(matches(pattern, path), expected, "{pattern} {path}");
        }
    }

    #[test]
    fn addresses_and_keys_are_looked_at() {
        assert!(is_secure("https://example.com/latest.json"));
        assert!(is_secure("http://127.0.0.1:8000/latest.json"));
        assert!(!is_secure("http://example.com/latest.json"));
        assert!(!is_secure("http://localhost.example.com/latest.json"));
        assert!(is_key("AgAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="));
        assert!(!is_key("AgAA"));
        assert!(is_repository("someone/a-game"));
        assert!(!is_repository("https://github.com/someone/a-game"));
    }
}
