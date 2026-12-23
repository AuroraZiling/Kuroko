//! A game that is not open, at a glance: what the start screen shows of it.

use std::{
    fs,
    path::{Path, PathBuf},
};

use kuroko_project::{AssetKind, MANIFEST_FILE, ResolvedTheme, THEME_FILE, Theme};
use serde::Serialize;

use crate::pictures;

/// The key of the background of the title screen.
const TITLE: &str = "title";

/// How a game looks from outside.
#[derive(Debug, PartialEq, Serialize)]
pub struct Cover {
    /// The picture of its title screen, or else its first background. `None`
    /// while it has neither.
    pub picture: Option<PathBuf>,
    /// Its theme, for a cover without a picture.
    pub look: ResolvedTheme,
}

/// The cover of the game in `folder`; `None` when there is no game.
pub fn of(folder: &Path) -> Option<Cover> {
    if !folder.join(MANIFEST_FILE).is_file() {
        return None;
    }
    // A theme that cannot be read is a problem for whoever opens the game.
    let theme = fs::read_to_string(folder.join(THEME_FILE)).ok();
    let theme: Theme = theme
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    Some(Cover {
        picture: picture(folder).map(|file| pictures::shown(folder, &file)),
        look: theme.resolve(),
    })
}

/// The file of the picture, as a path in the game.
fn picture(folder: &Path) -> Option<String> {
    let place = AssetKind::Bg.directories()[0];
    let known = AssetKind::Bg.extensions();
    let mut backgrounds: Vec<(bool, String)> = fs::read_dir(folder.join(place))
        .ok()?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter_map(|name| {
            let (key, extension) = name.rsplit_once('.')?;
            let known = known.contains(&extension.to_ascii_lowercase().as_str());
            known.then(|| (key != TITLE, name.clone()))
        })
        .collect();
    backgrounds.sort();
    let (_, first) = backgrounds.into_iter().next()?;
    Some(format!("{place}{first}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::Folder;

    const MANIFEST: &str =
        r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a" }"#;

    #[test]
    fn a_game_shows_its_title_picture_or_its_first_background() {
        let game = Folder::new("cover");
        let shown = || {
            let picture = of(&game.0).expect("a game").picture?;
            Some(picture.file_name()?.to_string_lossy().into_owned())
        };
        assert_eq!(of(&game.0), None);
        game.write(MANIFEST_FILE, MANIFEST);
        assert_eq!(shown(), None);
        game.write("assets/bg/sea.png", "");
        game.write("assets/bg/hill.webp", "");
        game.write("assets/bg/a note.txt", "");
        assert_eq!(shown().as_deref(), Some("hill.webp"));
        game.write("assets/bg/title.png", "");
        assert_eq!(shown().as_deref(), Some("title.png"));
    }

    #[test]
    fn a_game_shows_its_own_look() {
        let game = Folder::new("cover-look");
        game.write(MANIFEST_FILE, MANIFEST);
        game.write(THEME_FILE, r#"{ "preset": "paper-novel" }"#);
        let preset = || of(&game.0).expect("a game").look.preset;
        assert_eq!(preset(), "paper-novel");
        game.write(THEME_FILE, "{");
        assert_eq!(preset(), "glass-light");
    }
}
