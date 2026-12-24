//! The tools that look into the Studio that has the game open.

use std::{fs, path::Path};

use anyhow::Context as _;
use kuroko_tools::{
    files,
    live::{self, Ask, Place, Show},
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
            "A picture of the stage where Kuroko Studio is now, to look at framing and \
             overlaps. Go to the beat with `studio_jump_to` first. `show` is `stage` for the \
             stage alone, drawn off screen, so that Studio may be minimized; `words` for the \
             stage as it is in Studio's window, with the dialogue box and the choices, to look \
             at legibility; or `window` for all of Studio.",
            |dir, of: Capture| capture(dir, of),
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

/// What to picture.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Capture {
    /// `stage`, `words` or `window`; `stage` without it.
    #[serde(default)]
    show: Shown,
    /// How many pixels wide the stage alone is drawn; 1280 without it.
    #[schemars(range(min = 64, max = 3840))]
    width: Option<u32>,
}

#[derive(Default, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Shown {
    #[default]
    Stage,
    Words,
    Window,
}

impl From<Shown> for Show {
    fn from(shown: Shown) -> Self {
        match shown {
            Shown::Stage => Self::Stage,
            Shown::Words => Self::Words,
            Shown::Window => Self::Window,
        }
    }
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

fn capture(dir: &Path, Capture { show, width }: Capture) -> anyhow::Result<Answer> {
    let width = width.map(|width| width.clamp(64, 3840));
    let show = show.into();
    let said = say(dir, Ask::Capture { show, width })?;
    let file = said["file"].as_str().context("Studio took no picture")?;
    let path = files::inside(dir, file).context("the picture is not in the game's folder")?;
    let png = fs::read(&path).with_context(|| format!("cannot read `{file}`"))?;
    Ok(Answer::new(&said)?.with_picture(png))
}
