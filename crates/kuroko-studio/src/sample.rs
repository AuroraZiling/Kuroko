//! A story of two lines and a menu in the look of the open game: the screens
//! are arranged on it.

use kuroko_project::{
    AssetKind, Character, Dress, MANIFEST_FILE, Project, ProjectSource, SourceError,
};
use kuroko_tools::change;
use serde_json::json;

use crate::snapshot::called;

const SCENE: &str = "scenes/sample.scene.md";

/// The files of a game with this story in the place of its own.
pub(crate) struct Sample<S> {
    game: S,
    manifest: String,
    scene: String,
}

impl<S: ProjectSource> Sample<S> {
    /// `line` is what is said, and `options` what the menu under it offers.
    pub(crate) fn of(
        game: S,
        project: &Project,
        line: &str,
        options: &[String],
    ) -> Result<Self, String> {
        let manifest = game
            .read_text(MANIFEST_FILE)
            .map_err(|error| error.to_string())?;
        let manifest = change::manifest(&manifest, &["entry_scene"], Some(&json!("sample")))?;
        let assets = project.asset_files();
        let assets = assets.filter_map(called);
        let scenery = assets.filter(|(kind, _)| matches!(kind, AssetKind::Bg | AssetKind::Cg));
        // The title's picture may have words on it.
        let scenery = scenery.map(|(kind, key)| (kind != AssetKind::Bg, key == "title", key, kind));
        let scenery = scenery.min_by(|a, b| (a.0, a.1, &a.2).cmp(&(b.0, b.1, &b.2)));
        let drawn = |card: &&Character| {
            let face = card.default_expression();
            let sprite = face.and_then(|face| project.sprite(&card.id, face, Dress::default()));
            sprite.is_some_and(|sprite| !sprite.layers.is_empty())
        };
        let who = project.cast.iter().find(drawn);
        let who = who.or_else(|| project.cast.iter().next());
        let mut scene = "---\nid: sample\ntitle: Sample\n---\n\n## start\n\n".to_owned();
        if let Some((_, _, key, kind)) = scenery {
            scene += &format!("@{} {key}\n", kind.as_str());
        }
        let mut speaker = String::new();
        if let Some(card) = who {
            let face = card.default_expression();
            let face = face.map(|face| format!("/{face}")).unwrap_or_default();
            scene += &format!("@show {}{face}\n", card.id);
            speaker = format!("**{}**: ", card.name);
        }
        scene += &format!("\n{speaker}{line}\n\n@choice\n");
        for option in options {
            scene += &format!("- {option} -> @jump #end\n");
        }
        scene += "\n## end\n\n@ending sample\n";
        Ok(Self {
            game,
            manifest,
            scene,
        })
    }
}

impl<S: ProjectSource> ProjectSource for Sample<S> {
    fn files(&self) -> Vec<String> {
        let mut files = self.game.files();
        files.retain(|file| !file.starts_with("scenes/"));
        files.push(SCENE.to_owned());
        files.sort();
        files
    }

    fn read_text(&self, path: &str) -> Result<String, SourceError> {
        match path {
            MANIFEST_FILE => Ok(self.manifest.clone()),
            SCENE => Ok(self.scene.clone()),
            _ => self.game.read_text(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use kuroko_project::DirSource;
    use kuroko_runtime::{Game, Player};

    use super::*;

    #[test]
    fn it_is_a_story_without_problems_in_the_look_of_the_game() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../templates/starter-game");
        let game = DirSource::new(root).unwrap();
        let project = Project::load(&game).unwrap().project;
        let options = ["Stay".to_owned(), "Go".to_owned()];
        let sample = Sample::of(game, &project, "A line.", &options).unwrap();
        let loaded = Project::load(&sample).unwrap();
        let broken = loaded.diagnostics.iter().filter(|said| said.is_error());
        assert_eq!(broken.count(), 0, "{:?}", loaded.diagnostics);
        let mut player = Player::new(Game::from_source(&sample).unwrap());
        for ordinal in 0..2 {
            let anchor =
                json!({ "scene": "sample", "label": "start", "ordinal": ordinal, "text_hash": "" });
            let jump = serde_json::from_value(json!({ "op": "jump", "anchor": anchor })).unwrap();
            assert!(player.remote(jump).unwrap().is_some());
        }
        let view = serde_json::to_value(player.view()).unwrap();
        assert_eq!(view["beat"]["type"], "choice");
        assert_eq!(view["beat"]["prompt"]["runs"][0]["text"], "A line.");
        assert_eq!(view["beat"]["options"][1]["runs"][0]["text"], "Go");
        assert_eq!(loaded.project.manifest.entry_scene, "sample");
        assert!(sample.scene.contains("@bg hill\n@show haru/normal\n"));
    }
}
