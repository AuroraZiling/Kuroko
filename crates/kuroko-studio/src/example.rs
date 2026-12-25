//! The example that comes with Studio, before anybody makes a game of it.

use kuroko_tools::init::{self, Template};
use nsh_core::prelude::*;
use tempfile::TempDir;

/// The id its saves are kept under, which no game that is made from it has.
const ID: &str = "app.kuroko.studio.example";

/// The finished story of the starter game in a folder of the computer's
/// temporary ones, to be looked at and played there. The folder goes with it.
#[class]
pub struct StudioExample {
    folder: TempDir,
}

#[class]
impl StudioExample {
    /// Writes its files.
    pub async fn unpack() -> Result<StudioExample, String> {
        blocking(unpack)
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| format!("{error:#}"))
    }

    /// Where they are.
    pub fn folder(&self) -> String {
        self.folder.path().to_string_lossy().into_owned()
    }
}

fn unpack() -> anyhow::Result<StudioExample> {
    let folder = tempfile::Builder::new()
        .prefix("kuroko-example-")
        .tempdir()?;
    init::run(folder.path(), Template::Starter, None, Some(ID.to_owned()))?;
    Ok(StudioExample { folder })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{cover, workspace::Workspace};

    #[test]
    fn the_example_is_a_game_until_it_is_dropped() {
        let example = unpack().expect("a folder");
        let folder = example.folder.path().to_owned();
        let workspace = Workspace::open(&folder).expect("a game");
        assert_eq!(workspace.project().manifest.id, ID);
        let picture = cover::of(&folder).expect("a cover").picture;
        assert!(picture.is_some_and(|picture| picture.is_file()));
        drop((workspace, example));
        assert!(!folder.exists());
    }
}
