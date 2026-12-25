//! What is new, from `CHANGELOG.md`, which is not in the repository: a release
//! made without it has no notes.

use anyhow::Context as _;

/// The section of `version` in `changelog`, without its heading.
pub(crate) fn of(changelog: &str, version: &str) -> anyhow::Result<String> {
    let mut lines = changelog.lines();
    let is_heading = |line: &&str| {
        let title = line.strip_prefix("## ").unwrap_or_default();
        title.split_whitespace().next() == Some(version)
    };
    lines
        .find(is_heading)
        .with_context(|| format!("CHANGELOG.md has no section `## {version}`"))?;
    let section: Vec<_> = lines.take_while(|line| !line.starts_with("## ")).collect();
    let notes = section.join("\n").trim().to_owned();
    anyhow::ensure!(
        !notes.is_empty(),
        "CHANGELOG.md says nothing about {version}"
    );
    Ok(notes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_notes_are_the_section_of_the_version() {
        let changelog = "# Changes\n\n## 0.2.0 (2027-01-31)\n\n- New.\n\n### Saves\n\n- Load.\n\n## 0.1.0\n\n## 0.0.1\n- Old.\n";
        let of = |version| super::of(changelog, version);
        assert_eq!(of("0.2.0").unwrap(), "- New.\n\n### Saves\n\n- Load.");
        assert_eq!(of("0.0.1").unwrap(), "- Old.");
        assert!(of("0.1.0").is_err() && of("0.2").is_err());
    }
}
