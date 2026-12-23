//! The tools that look into the Studio that has the game open.

use std::{fs, path::Path};

use anyhow::Context as _;
use kuroko_tools::{
    files,
    live::{self, Ask, Place},
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::{
    game::Nothing,
    tool::{Answer, Tool},
};

/// Whether a Studio has the game in `dir` open.
pub(crate) fn is_open(dir: &Path) -> bool {
    live::find(dir).is_some()
}

/// The tools, in the order they are listed.
pub(crate) fn tools() -> Vec<Tool> {
    vec![
        Tool::new(
            "studio_get_focus",
            "What the author looks at",
            "What is in front of the person at Kuroko Studio: the part of the game that is open \
             (`view`), the scene, the line the caret is in with its beat, the character or page \
             of notes they selected, the files they have not saved, and whether they are \
             playing the game there.",
            |dir, _: Nothing| ask(dir, Ask::Focus),
        ),
        Tool::new(
            "studio_jump_to",
            "Go to a place in Studio",
            "Opens a place of the script in Kuroko Studio, and plays the stage there: a line, a \
             beat by its frozen id, or a label. The person at Studio sees it move.",
            |dir, place: JumpTo| ask(dir, Ask::Jump(place.into())),
        )
        .changing(),
        Tool::new(
            "studio_capture_stage",
            "Picture of the stage",
            "A picture of the stage as Kuroko Studio shows it now, with the dialogue box and \
             the characters, to look at framing, overlaps and legibility. Go to the beat with \
             `studio_jump_to` first.",
            |dir, _: Nothing| capture(dir),
        ),
        Tool::new(
            "studio_reload",
            "Read the files again",
            "Makes Kuroko Studio read the game's files again now, and says which had changed. \
             It does so by itself moments after a file is written; call this to be sure before \
             looking.",
            |dir, _: Nothing| ask(dir, Ask::Reload),
        ),
    ]
}

/// One place: a line, else a beat, else a label, else the scene's start.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct JumpTo {
    /// The scene's id, such as `ch01_post_office`.
    scene: String,
    /// A line of the scene's file, from 1, as `scene_read` and the
    /// diagnostics give them.
    #[schemars(range(min = 1))]
    line: Option<u32>,
    /// The frozen id of a beat, from its `<!-- @id … -->`.
    beat: Option<String>,
    /// A label of the scene.
    label: Option<String>,
}

impl From<JumpTo> for Place {
    fn from(place: JumpTo) -> Self {
        Self {
            scene: place.scene,
            label: place.label,
            line: place.line,
            beat: place.beat,
        }
    }
}

fn say(dir: &Path, question: Ask) -> anyhow::Result<Value> {
    let studio = live::find(dir).context("Kuroko Studio does not have this game open")?;
    live::ask(&studio, question)
}

fn ask(dir: &Path, question: Ask) -> anyhow::Result<Answer> {
    Answer::new(&say(dir, question)?)
}

fn capture(dir: &Path) -> anyhow::Result<Answer> {
    let said = say(dir, Ask::Capture)?;
    let file = said["file"].as_str().context("Studio took no picture")?;
    let path = files::inside(dir, file).context("the picture is not in the game's folder")?;
    let png = fs::read(&path).with_context(|| format!("cannot read `{file}`"))?;
    Ok(Answer::new(&said)?.with_picture(png))
}
