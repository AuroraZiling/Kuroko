//! What the player sees and may do.

use std::collections::BTreeMap;

use kuroko_project::{CallKind, FaceCut, Offset};
use kuroko_script::{Value, ast::DialogueMode};
use serde::{Deserialize, Serialize};

use crate::{
    language::Origin,
    snapshot::StageFrame,
    text::{TextMark, TextRun},
};

/// The result of a command: how the stage gets to the next beat, and the beat.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Transition {
    /// The staging before the beat, in order; never empty. Each frame holds
    /// for its `hold_ms` before the next one. The beat starts with the last.
    pub frames: Vec<StageFrame>,
    /// The beat.
    pub view: View,
    /// Whether everything is shown at once, as after a rollback: no
    /// typewriter, no staging on the way.
    pub instant: bool,
    /// Problems in the script that were passed over.
    pub notices: Vec<String>,
}

/// What the player sees besides the stage.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct View {
    /// What the story stopped for.
    pub beat: Beat,
    /// How dialogue is shown.
    pub mode: DialogueMode,
    /// The full-screen page in `nvl` mode, or the messages in `chat` mode, the
    /// current line included.
    pub page: Vec<PageLine>,
    /// Whose phone the messages are on: a character's id, or the name of
    /// somebody without a card.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub own: Option<String>,
    /// The built-in HUD's values, or `None` while it is hidden.
    pub hud: Option<Vec<HudValue>>,
    /// Whether the player has read this beat before.
    pub seen: bool,
    /// How many beats the player can go back.
    pub rollback: usize,
}

/// What the story stopped for.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Beat {
    /// The story has not started.
    Ready,
    /// A line, until the player advances.
    Line(LineView),
    /// A menu, until the player chooses.
    Choice(ChoiceView),
    /// A custom screen or function, until it returns.
    Call(CallView),
    /// A pause that ends by itself.
    Wait(WaitView),
    /// A video that plays once.
    Video(VideoView),
    /// The story is over.
    Ended(EndedView),
}

impl Beat {
    /// Whether the player can go back to it. Going back to a pause would only
    /// play it again, and to a function only run it again.
    pub(crate) fn is_kept(&self) -> bool {
        match self {
            Beat::Wait(_) | Beat::Video(_) => false,
            Beat::Call(call) => call.kind == CallKind::Ui,
            _ => true,
        }
    }

    pub(crate) fn state(&self) -> &'static str {
        match self {
            Beat::Ready => "not started",
            Beat::Line(_) => "showing a line",
            Beat::Choice(_) => "waiting for a choice",
            Beat::Call(_) => "waiting for a call",
            Beat::Wait(_) => "pausing",
            Beat::Video(_) => "playing a video",
            Beat::Ended(_) => "over",
        }
    }
}

/// Who speaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speaker {
    /// The character's id, or `None` for a name without a card.
    pub id: Option<String>,
    /// The name on the nameplate.
    pub name: String,
    /// The nameplate's color.
    pub color: Option<String>,
}

/// A line of dialogue or narration.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineView {
    /// Who speaks; `None` for narration.
    pub speaker: Option<Speaker>,
    /// The text.
    pub runs: Vec<TextRun>,
    /// The text in the player's second language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<Vec<TextRun>>,
    /// Pauses and staging between its characters.
    pub marks: Vec<TextMark>,
    /// The staging of each cue mark, in order.
    pub cues: Vec<StageFrame>,
    /// The voice clip that goes with it.
    pub voice: Option<VoiceView>,
    /// The face beside it, for a speaker whose card has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<FaceView>,
    /// Whether the story goes on by itself once the line is shown (`{nw}`).
    pub auto_advance: bool,
}

/// The face of who speaks, beside what they say.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FaceView {
    /// The id of the character.
    pub character: String,
    /// Their expression.
    pub expression: String,
    /// The images, from bottom to top; none means a placeholder.
    pub layers: Vec<String>,
    /// Where the left and the top of each are on the lowest one, in pixels of
    /// that; `None` for one that lies over the whole. Empty when all do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offsets: Vec<Offset>,
    /// The part of them that is the face; all of it without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cut: Option<FaceCut>,
}

/// A voice clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceView {
    /// The key scripts use.
    pub key: String,
    /// The file.
    pub path: Option<String>,
    /// The id of the speaking character.
    pub character: Option<String>,
}

/// A line already shown.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageLine {
    /// Who spoke.
    pub speaker: Option<Speaker>,
    /// The text.
    pub runs: Vec<TextRun>,
    /// The text in the player's second language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<Vec<TextRun>>,
    /// Where it came from, in a story that has translations. What the player
    /// sees leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<Origin>,
    /// The expression of its face, for a speaker whose card has one. What the
    /// player sees leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
}

/// A choice menu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChoiceView {
    /// The line the menu answers.
    pub prompt: Option<PageLine>,
    /// The face beside that line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub face: Option<FaceView>,
    /// The options shown.
    pub options: Vec<OptionView>,
    /// How long the player has, where the script says so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<LimitView>,
}

/// The time there is for a choice. Keeping it is for the host: the VM knows no
/// time, and takes what happens at its end as any other choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct LimitView {
    /// How long, in milliseconds, before the player's setting.
    pub timeout_ms: u32,
    /// The [`index`](OptionView::index) of the option to choose then.
    pub default: usize,
}

/// One option of a menu.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OptionView {
    /// Its position in the script, hidden options included: what
    /// [`choose`](crate::Vm::choose) takes.
    pub index: usize,
    /// The text.
    pub runs: Vec<TextRun>,
    /// The text in the player's second language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<Vec<TextRun>>,
    /// Whether it can be chosen.
    pub enabled: bool,
    /// Why not.
    pub hint: Option<String>,
    /// Whether the player has chosen it before, in any playthrough.
    pub chosen: bool,
}

/// A suspended `@call`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CallView {
    /// What [`resume_call`](crate::Vm::resume_call) must name.
    pub id: u32,
    /// `ui:Name` or `logic:Name`.
    pub target: String,
    /// What runs it.
    pub kind: CallKind,
    /// Its module, project-relative.
    pub module: String,
    /// The arguments.
    pub args: BTreeMap<String, Value>,
}

/// A timed pause.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WaitView {
    /// How long, in milliseconds.
    pub duration_ms: u32,
    /// Whether a click cannot end it early.
    pub locked: bool,
}

/// A video that plays once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VideoView {
    /// The key scripts use.
    pub key: String,
    /// The file; without one the video is a placeholder card.
    pub path: Option<String>,
    /// Whether a click ends it early.
    pub skippable: bool,
}

/// The end of the story.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndedView {
    /// The ending's id; `None` when the story just stopped or returned.
    pub ending: Option<String>,
    /// Its title.
    pub title: Option<String>,
}

/// One value of the HUD.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HudValue {
    /// The label.
    pub label: String,
    /// The value.
    pub value: Value,
}

/// A line of the backlog.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BacklogEntry {
    /// How many beats back it is: what [`rollback`](crate::Vm::rollback) takes.
    pub steps: usize,
    /// Who spoke.
    pub speaker: Option<Speaker>,
    /// The text.
    pub runs: Vec<TextRun>,
    /// The text in the player's second language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<Vec<TextRun>>,
    /// The voice clip, for replaying it.
    pub voice: Option<VoiceView>,
}

/// What the player decided at a beat that asked them to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Decision {
    /// The option they chose.
    Choice(usize),
    /// What the call returned.
    Call(Option<Value>),
    /// What a `@random` gave: chance decides, not the player.
    Random(i64),
}
