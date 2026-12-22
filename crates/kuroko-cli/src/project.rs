//! Reading a game from its folder.

use std::path::Path;

use anyhow::Context as _;
use kuroko_project::{CheckReport, DirSource, LoadedProject, MANIFEST_FILE, Project, check};

use crate::output::Finding;

/// A game and what is wrong with it.
pub(crate) struct Game {
    pub(crate) source: DirSource,
    pub(crate) loaded: LoadedProject,
    pub(crate) report: CheckReport,
}

impl Game {
    pub(crate) fn open(dir: &Path) -> anyhow::Result<Self> {
        let source = DirSource::new(dir)
            .with_context(|| format!("cannot read the folder `{}`", dir.display()))?;
        if !dir.join(MANIFEST_FILE).is_file() {
            anyhow::bail!(
                "`{}` is not a game: it has no {MANIFEST_FILE}",
                dir.display()
            );
        }
        let loaded = Project::load(&source)?;
        let report = check(&loaded);
        Ok(Self {
            source,
            loaded,
            report,
        })
    }

    pub(crate) fn project(&self) -> &Project {
        &self.loaded.project
    }

    pub(crate) fn findings(&self) -> Vec<Finding> {
        self.report.diagnostics.iter().map(Finding::from).collect()
    }

    /// The errors that keep the story from being played.
    pub(crate) fn errors(&self) -> Vec<Finding> {
        let mut findings = self.findings();
        findings.retain(Finding::is_error);
        findings
    }
}
