//! Reading a game from its folder.

use std::path::Path;

use anyhow::Context as _;
use kuroko_project::{CheckReport, DirSource, LoadedProject, MANIFEST_FILE, Project};

use crate::{check, finding::Finding, models::Models};

/// A game and what is wrong with it.
pub struct Game {
    /// Its files.
    pub source: DirSource,
    /// What they say.
    pub loaded: LoadedProject,
    /// What is wrong between them.
    pub report: CheckReport,
    /// What is in the models of its characters.
    pub models: Models,
}

impl Game {
    /// Reads the game in `dir`.
    pub fn open(dir: &Path) -> anyhow::Result<Self> {
        let source = DirSource::new(dir)
            .with_context(|| format!("cannot read the folder `{}`", dir.display()))?;
        if !dir.join(MANIFEST_FILE).is_file() {
            anyhow::bail!(
                "`{}` is not a game: it has no {MANIFEST_FILE}",
                dir.display()
            );
        }
        let loaded = Project::load(&source)?;
        let mut models = Models::new(dir);
        let report = check(&loaded, &mut models);
        Ok(Self {
            source,
            loaded,
            report,
            models,
        })
    }

    /// The game itself.
    pub fn project(&self) -> &Project {
        &self.loaded.project
    }

    /// Everything wrong with it, its own screens aside.
    pub fn findings(&self) -> Vec<Finding> {
        self.report.diagnostics.iter().map(Finding::from).collect()
    }

    /// The errors that keep the story from being played.
    pub fn errors(&self) -> Vec<Finding> {
        let mut findings = self.findings();
        findings.retain(Finding::is_error);
        findings
    }
}
