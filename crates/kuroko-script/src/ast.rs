//! The syntax tree of a `.scene.md` file.
//!
//! Equality is semantic: source spans and blank lines are [`Trivia`] and
//! never make two trees differ.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::{
    expr::Expr,
    name::fill_name,
    span::{Span, Trivia},
};

/// A parsed scene file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SceneAst {
    /// The YAML header, when the file has one.
    pub frontmatter: Option<Frontmatter>,
    /// Comments written before the first heading of a scene without other
    /// content there.
    pub preamble: Vec<Block>,
    /// The scene's labels, in order.
    pub labels: Vec<Label>,
}

/// How dialogue is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogueMode {
    /// One beat at a time in the bottom dialogue box.
    #[default]
    Adv,
    /// Beats accumulate over the full screen.
    Nvl,
    /// One beat at a time in a bubble beside who speaks.
    Bubble,
    /// Beats are the messages of a conversation on a phone.
    Chat,
}

/// The YAML header of a scene.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Frontmatter {
    /// The YAML text between the `---` fences, kept verbatim.
    pub raw: String,
    /// `id`: the scene id, the file name without `.scene.md` when absent.
    pub id: Option<String>,
    /// `title`: shown in save slots.
    pub title: Option<String>,
    /// `chapter`: the chapter the scene belongs to.
    pub chapter: Option<String>,
    /// `default_mode`: the mode the scene starts in.
    pub default_mode: Option<DialogueMode>,
    /// The header, fences included.
    pub span: Trivia<Span>,
}

/// A graph node: `## id | Title` and what follows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Label {
    /// The label id, unique in its scene.
    pub id: String,
    /// The display title.
    pub title: Option<String>,
    /// Whether the label is the `start` implied by content before any heading.
    pub implicit: bool,
    /// The label's content.
    pub body: Vec<Block>,
    /// The heading line, or an empty span where an implicit label starts.
    pub span: Trivia<Span>,
}

/// A frozen beat id, `<!-- @id ch01_001 -->`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BeatId {
    /// The id.
    pub id: String,
    /// The comment holding it.
    pub span: Trivia<Span>,
}

/// One line or paragraph of a label.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// What the block is.
    pub kind: BlockKind,
    /// The frozen id written before a beat.
    pub id: Option<BeatId>,
    /// A comment ending the block's line.
    pub trailing_comment: Option<String>,
    /// Whether a blank line separates the block from what precedes it.
    pub blank_before: Trivia<bool>,
    /// The block, without its frozen id.
    pub span: Trivia<Span>,
}

/// The kinds of blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    /// `<!-- ... -->` on lines of its own; the text between the markers.
    Comment(String),
    /// A single-line `@` directive.
    Directive(Directive),
    /// `**Speaker**: text`.
    Dialogue(Dialogue),
    /// A plain paragraph.
    Narration(Vec<Inline>),
    /// `@if` ... `@endif`.
    If(IfBlock),
    /// `@choice` and its options.
    Choice(Choice),
    /// Source the parser could not understand, kept verbatim so that
    /// formatting never loses text.
    Invalid(String),
}

impl Block {
    /// Whether the block is a beat: a point where the story stops for the player.
    pub fn is_beat(&self) -> bool {
        match &self.kind {
            BlockKind::Dialogue(_) | BlockKind::Narration(_) | BlockKind::Choice(_) => true,
            BlockKind::Directive(directive) => directive.is_beat(),
            BlockKind::Comment(_) | BlockKind::If(_) | BlockKind::Invalid(_) => false,
        }
    }
}

/// A line spoken by a character.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dialogue {
    /// The speaker's id, name or alias.
    pub speaker: String,
    /// Where the speaker is written.
    pub speaker_span: Trivia<Span>,
    /// `as "..."`: the name shown instead of the character's.
    pub display_as: Option<String>,
    /// The expression the speaker changes to.
    pub expression: Option<String>,
    /// The voice clip.
    pub voice: Option<String>,
    /// What is said.
    pub text: Vec<Inline>,
}

/// `@if` with its branches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IfBlock {
    /// `@if`, any `@elif`, then an optional `@else` (without a condition).
    pub branches: Vec<IfBranch>,
    /// A comment ending the `@endif` line.
    pub end_comment: Option<String>,
}

/// One branch of an [`IfBlock`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IfBranch {
    /// The condition; `None` for `@else`.
    pub condition: Option<Expr>,
    /// The branch's content.
    pub body: Vec<Block>,
    /// A comment ending the branch's directive line.
    pub trailing_comment: Option<String>,
    /// The directive line.
    pub span: Trivia<Span>,
}

/// A choice menu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// The options, in order.
    pub options: Vec<ChoiceOption>,
    /// `timeout=5s default=2`: how long the player has, and what happens then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<ChoiceLimit>,
}

/// The time a player has for a choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChoiceLimit {
    /// How long, in milliseconds.
    pub timeout_ms: u32,
    /// The option taken when it is over, counted from 0. Scripts count from 1.
    pub default: usize,
}

/// One option of a [`Choice`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChoiceOption {
    /// Comments written on lines before the option.
    pub leading_comments: Vec<String>,
    /// The option's text.
    pub label: Vec<Inline>,
    /// `[if: ...]`: the option is hidden unless this holds.
    pub condition: Option<Expr>,
    /// `[disabled_if: ..., hint: "..."]`: the option is shown but cannot be chosen.
    pub disabled_if: Option<DisabledIf>,
    /// What choosing it does. Without a `@jump` the story goes on after the menu.
    pub actions: Vec<Action>,
    /// A comment ending the option's line.
    pub trailing_comment: Option<String>,
    /// The option's line.
    pub span: Trivia<Span>,
}

/// When an option cannot be chosen, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DisabledIf {
    /// The option is disabled while this holds.
    pub condition: Expr,
    /// Shown to the player while it is.
    pub hint: Option<String>,
}

/// A directive inside a line: a choice's action or a `{do: ...}` cue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Action {
    /// The directive.
    pub directive: Directive,
    /// Where it was written.
    pub span: Trivia<Span>,
}

/// A piece of text or an inline tag.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inline {
    /// What it is.
    pub kind: InlineKind,
    /// Where it was written.
    pub span: Trivia<Span>,
}

/// The kinds of inline content.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InlineKind {
    /// Literal text; `\n` is a line break of the source paragraph.
    Text(String),
    /// `{w}` waits for the player, `{w=0.5}` for that long (in milliseconds here).
    Pause(Option<u32>),
    /// `{nw}`: the beat goes on by itself once shown.
    NoWait,
    /// `{speed=0.5}...{/speed}`: a factor on the typewriter's speed.
    Speed(f64, Vec<Inline>),
    /// `{shake}...{/shake}`
    Shake(Vec<Inline>),
    /// `{wave}...{/wave}`
    Wave(Vec<Inline>),
    /// `{color=#hex}...{/color}`
    Color(String, Vec<Inline>),
    /// `{size=1.2}...{/size}`: a factor on the text size.
    Size(f64, Vec<Inline>),
    /// `{b}...{/b}`
    Bold(Vec<Inline>),
    /// `{i}...{/i}`
    Italic(Vec<Inline>),
    /// `{font=letter}...{/font}`: one of the theme's `typography.fonts`.
    Font(String, Vec<Inline>),
    /// `{term:<key>|<words>}`: words with an entry in the glossary.
    Term {
        /// The entry.
        key: String,
        /// The words that lead to it.
        text: String,
    },
    /// `{ruby:base|rt}`
    Ruby {
        /// The annotated text.
        base: String,
        /// The annotation.
        text: String,
    },
    /// `{do: @se slap; @show rin/shocked}`: staging fired mid-line.
    Do(Vec<Action>),
    /// `{{path}}`: a variable's value.
    Var(String),
    /// `<!-- ... -->` inside a paragraph.
    Comment(String),
}

impl InlineKind {
    /// What is inside a tag that has an end, such as `{shake}`.
    pub fn children(&self) -> Option<&[Inline]> {
        match self {
            InlineKind::Speed(_, children)
            | InlineKind::Shake(children)
            | InlineKind::Wave(children)
            | InlineKind::Color(_, children)
            | InlineKind::Size(_, children)
            | InlineKind::Bold(children)
            | InlineKind::Italic(children)
            | InlineKind::Font(_, children) => Some(children),
            _ => None,
        }
    }

    /// The same, for changing it.
    pub fn children_mut(&mut self) -> Option<&mut Vec<Inline>> {
        match self {
            InlineKind::Speed(_, children)
            | InlineKind::Shake(children)
            | InlineKind::Wave(children)
            | InlineKind::Color(_, children)
            | InlineKind::Size(_, children)
            | InlineKind::Bold(children)
            | InlineKind::Italic(children)
            | InlineKind::Font(_, children) => Some(children),
            _ => None,
        }
    }
}

/// A named animation with an optional duration, `dissolve(0.8s)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Animation {
    /// The animation's name.
    pub name: String,
    /// The key of the picture that says where a [`RULE`] transition comes
    /// first: `rule("masks/clock.png", 0.8s)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
    /// Its duration in milliseconds, the engine's default when absent.
    pub duration_ms: Option<u32>,
}

/// Where a sprite stands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// A named slot.
    Slot(Slot),
    /// Normalized stage coordinates of the sprite's anchor.
    Point(f64, f64),
}

/// How a character or a prop is drawn, beyond its picture. What a directive
/// leaves out stays as it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// How far it is turned about its anchor, in degrees; clockwise is positive.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotate: Option<f64>,
    /// From 0, where it is not to be seen, to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f64>,
    /// The color its picture is multiplied by, `#rrggbb`, or [`NO_TINT`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<String>,
    /// How it lies over what is behind it: one of [`BLENDS`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blend: Option<String>,
}

impl Look {
    /// Whether the directive says nothing about it.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What an animation or an effect is on: `rin`, `prop:lantern` or `camera`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Subject {
    /// A character, by id, name or alias.
    Character(String),
    /// A prop, by key.
    Prop(String),
    /// The camera.
    Camera,
}

/// What stands before the key of a prop in a [`Subject`].
const PROP_SUBJECT: &str = "prop:";

impl From<String> for Subject {
    fn from(text: String) -> Self {
        match text.strip_prefix(PROP_SUBJECT) {
            Some(key) => Subject::Prop(key.to_owned()),
            None if text == "camera" => Subject::Camera,
            None => Subject::Character(text),
        }
    }
}

impl From<Subject> for String {
    fn from(subject: Subject) -> Self {
        subject.to_string()
    }
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Subject::Character(id) => f.write_str(id),
            Subject::Prop(key) => write!(f, "{PROP_SUBJECT}{key}"),
            Subject::Camera => f.write_str("camera"),
        }
    }
}

/// Where a sound comes from, and how dull it is.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tone {
    /// From -1, all on the left, to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pan: Option<f64>,
    /// What is above this many hertz is taken away, as a wall does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lowpass: Option<f64>,
}

impl Tone {
    /// Whether the sound is as it was recorded.
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// The named slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Slot {
    FarLeft,
    Left,
    CenterLeft,
    Center,
    CenterRight,
    Right,
    FarRight,
}

impl Slot {
    /// Every slot, from left to right.
    pub const ALL: [Slot; 7] = [
        Slot::FarLeft,
        Slot::Left,
        Slot::CenterLeft,
        Slot::Center,
        Slot::CenterRight,
        Slot::Right,
        Slot::FarRight,
    ];

    /// The slot's name in scripts.
    pub fn name(self) -> &'static str {
        match self {
            Slot::FarLeft => "far_left",
            Slot::Left => "left",
            Slot::CenterLeft => "center_left",
            Slot::Center => "center",
            Slot::CenterRight => "center_right",
            Slot::Right => "right",
            Slot::FarRight => "far_right",
        }
    }

    /// The slot's normalized horizontal position.
    pub fn x(self) -> f64 {
        match self {
            Slot::FarLeft => 0.15,
            Slot::Left => 0.25,
            Slot::CenterLeft => 0.35,
            Slot::Center => 0.50,
            Slot::CenterRight => 0.65,
            Slot::Right => 0.75,
            Slot::FarRight => 0.85,
        }
    }
}

/// What `@stop` stops.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopTarget {
    /// The music.
    Bgm,
    /// One ambient loop, or all of them.
    Bgs(Option<String>),
    /// One sound effect that repeats, by its key, or all of them.
    Se(Option<String>),
    /// The voice line.
    Voice,
    /// Every bus.
    All,
}

/// What `@mode` switches to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeChange {
    /// The dialogue box.
    Adv,
    /// Full-screen text.
    Nvl,
    /// Full-screen text, starting a fresh page.
    NvlClear,
    /// Bubbles beside who speaks.
    Bubble,
    /// Messages on a phone, starting a new conversation.
    Chat,
}

impl ModeChange {
    /// Every one of them, as scripts write them.
    pub const NAMES: [(&'static str, ModeChange); 5] = [
        ("adv", ModeChange::Adv),
        ("nvl", ModeChange::Nvl),
        ("nvl_clear", ModeChange::NvlClear),
        ("bubble", ModeChange::Bubble),
        ("chat", ModeChange::Chat),
    ];

    /// How scripts write it.
    pub fn name(self) -> &'static str {
        let named = Self::NAMES.iter().find(|(_, mode)| *mode == self);
        named.map_or("adv", |(name, _)| name)
    }

    /// The mode it leads to.
    pub fn mode(self) -> DialogueMode {
        match self {
            ModeChange::Adv => DialogueMode::Adv,
            ModeChange::Nvl | ModeChange::NvlClear => DialogueMode::Nvl,
            ModeChange::Bubble => DialogueMode::Bubble,
            ModeChange::Chat => DialogueMode::Chat,
        }
    }

    /// What a scene begins with whose `default_mode` is `mode`.
    pub fn starting(mode: DialogueMode) -> Self {
        match mode {
            DialogueMode::Adv => ModeChange::Adv,
            DialogueMode::Nvl => ModeChange::NvlClear,
            DialogueMode::Bubble => ModeChange::Bubble,
            DialogueMode::Chat => ModeChange::Chat,
        }
    }
}

/// Assignment operators of `@set`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum AssignOp {
    Set,
    Add,
    Sub,
    Mul,
}

impl AssignOp {
    /// The operator as written.
    pub fn symbol(self) -> &'static str {
        match self {
            AssignOp::Set => "=",
            AssignOp::Add => "+=",
            AssignOp::Sub => "-=",
            AssignOp::Mul => "*=",
        }
    }
}

/// The target of a `@jump`, or of the `@call` of a label.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JumpTarget {
    /// The scene, or `None` for the current one.
    pub scene: Option<String>,
    /// The label.
    pub label: String,
}

impl std::fmt::Display for JumpTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let scene = self.scene.as_deref().unwrap_or_default();
        write!(f, "{scene}#{}", self.label)
    }
}

/// A `@call` of a label: the story comes back to the line after it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabelCall {
    /// The label.
    pub target: JumpTarget,
    /// The named arguments, in order: the label reads them as `local.<name>`.
    pub args: Vec<(String, Expr)>,
    /// The variable receiving what `@return` gives.
    pub bind: Option<String>,
}

/// A directive of the project's own, defined in `directives.yaml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomDirective {
    /// Its name as written after `@`.
    pub custom: String,
    /// The parameters given, in order, as they are written.
    pub args: Vec<(String, String)>,
    /// What it stands for here, with the parameters filled in.
    pub body: Vec<Directive>,
}

/// A `@call` of the game's own TSX, with its arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallDirective {
    /// `ui:Name` or `logic:Name`.
    pub target: String,
    /// The named arguments, in order.
    pub args: Vec<(String, Expr)>,
    /// The variable receiving the result.
    pub bind: Option<String>,
}

/// Every single-line directive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "name", rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Directive {
    Bg {
        key: String,
        description: Option<String>,
        transition: Option<Animation>,
        wait: bool,
    },
    Cg {
        key: String,
        description: Option<String>,
        transition: Option<Animation>,
        unlock: Option<bool>,
        wait: bool,
    },
    Show {
        character: String,
        expression: Option<String>,
        /// What they wear from now on.
        outfit: Option<String>,
        /// How they stand, for as long as they are on stage.
        pose: Option<String>,
        at: Option<Placement>,
        scale: Option<f64>,
        flip: Option<bool>,
        z: Option<i32>,
        #[serde(default, skip_serializing_if = "Look::is_empty")]
        look: Look,
        enter: Option<Animation>,
        wait: bool,
    },
    Move {
        character: String,
        at: Option<Placement>,
        scale: Option<f64>,
        /// Everything but how it blends, which cannot move.
        #[serde(default, skip_serializing_if = "Look::is_empty")]
        look: Look,
        duration_ms: Option<u32>,
        ease: Option<String>,
        wait: bool,
    },
    Hide {
        /// `None` hides everyone.
        character: Option<String>,
        exit: Option<Animation>,
        wait: bool,
    },
    /// A thing on stage: it comes on, or is placed anew.
    Prop {
        /// `None` is every prop, with `clear` only.
        key: Option<String>,
        description: Option<String>,
        /// Where its middle is.
        at: Option<Placement>,
        /// Its height, against the stage's.
        size: Option<f64>,
        flip: Option<bool>,
        z: Option<i32>,
        #[serde(default, skip_serializing_if = "Look::is_empty")]
        look: Look,
        enter: Option<Animation>,
        duration_ms: Option<u32>,
        ease: Option<String>,
        /// It leaves.
        clear: bool,
        exit: Option<Animation>,
        wait: bool,
    },
    /// Plays an animation of the project's, `animations/<name>.yaml`.
    Animate {
        on: Subject,
        /// `None` ends the one that repeats.
        animation: Option<String>,
        wait: bool,
    },
    Camera {
        zoom: Option<f64>,
        pan: Option<(f64, f64)>,
        /// How far it leans to the right, in degrees.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roll: Option<f64>,
        /// Intensity from 0 to 1, and duration.
        shake: Option<(f64, Option<u32>)>,
        duration_ms: Option<u32>,
        reset: bool,
        wait: bool,
    },
    Fx {
        effect: String,
        intensity: Option<f64>,
        duration_ms: Option<u32>,
        clear: bool,
        /// The one it is on; the whole stage without one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        on: Option<Subject>,
    },
    Video {
        key: String,
        skippable: Option<bool>,
        #[serde(rename = "loop")]
        looped: Option<bool>,
    },
    Bgm {
        key: String,
        /// The music that follows once this one came to its end.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        next: Option<String>,
        fade_ms: Option<u32>,
        volume: Option<f64>,
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
        /// Seconds.
        loop_start: Option<f64>,
        /// Seconds.
        loop_end: Option<f64>,
    },
    Bgs {
        id: String,
        key: String,
        fade_ms: Option<u32>,
        volume: Option<f64>,
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
    },
    Se {
        key: String,
        volume: Option<f64>,
        rate: Option<f64>,
        #[serde(default, skip_serializing_if = "Tone::is_plain")]
        tone: Tone,
        /// It repeats until a `@stop se`.
        #[serde(rename = "loop", default, skip_serializing_if = "std::ops::Not::not")]
        looped: bool,
        /// How long one that repeats takes to come in.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fade_ms: Option<u32>,
    },
    Voice {
        key: String,
        character: Option<String>,
    },
    Stop {
        target: StopTarget,
        fade_ms: Option<u32>,
    },
    Mode {
        mode: ModeChange,
        /// Whose phone the messages of a `chat` are on.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        own: Option<String>,
    },
    Hud {
        visible: bool,
    },
    Wait {
        duration_ms: u32,
        lock: bool,
    },
    Set {
        var: String,
        var_span: Trivia<Span>,
        op: AssignOp,
        value: Expr,
    },
    /// `@local n = 3`: a value that lives until the called label returns.
    Local {
        /// The name, without `local.`.
        var: String,
        var_span: Trivia<Span>,
        value: Expr,
    },
    /// `@random roll = 1..6`: a whole number from `low` to `high`, both included.
    Random {
        var: String,
        var_span: Trivia<Span>,
        low: Expr,
        high: Expr,
    },
    Jump(JumpTarget),
    Call(CallDirective),
    CallLabel(LabelCall),
    Ending {
        id: String,
        title: Option<String>,
    },
    Return {
        /// What the `@call` that led here gives.
        value: Option<Expr>,
    },
    Custom(CustomDirective),
}

impl Directive {
    /// The directive's name as written after `@`.
    pub fn name(&self) -> &str {
        match self {
            Directive::Bg { .. } => "bg",
            Directive::Cg { .. } => "cg",
            Directive::Show { .. } => "show",
            Directive::Move { .. } => "move",
            Directive::Hide { .. } => "hide",
            Directive::Prop { .. } => "prop",
            Directive::Animate { .. } => "animate",
            Directive::Camera { .. } => "camera",
            Directive::Fx { .. } => "fx",
            Directive::Video { .. } => "video",
            Directive::Bgm { .. } => "bgm",
            Directive::Bgs { .. } => "bgs",
            Directive::Se { .. } => "se",
            Directive::Voice { .. } => "voice",
            Directive::Stop { .. } => "stop",
            Directive::Mode { .. } => "mode",
            Directive::Hud { .. } => "hud",
            Directive::Wait { .. } => "wait",
            Directive::Set { .. } => "set",
            Directive::Local { .. } => "local",
            Directive::Random { .. } => "random",
            Directive::Jump(_) => "jump",
            Directive::Call(_) | Directive::CallLabel(_) => "call",
            Directive::Ending { .. } => "ending",
            Directive::Return { .. } => "return",
            Directive::Custom(custom) => &custom.custom,
        }
    }

    /// The names in it that may have variables in them: the keys of assets,
    /// expressions, outfits and poses.
    fn names(&self) -> [Option<&String>; 3] {
        match self {
            Directive::Bg {
                key, transition, ..
            }
            | Directive::Cg {
                key, transition, ..
            } => {
                let mask = transition.as_ref().and_then(|change| change.mask.as_ref());
                [Some(key), mask, None]
            }
            Directive::Show {
                expression,
                outfit,
                pose,
                ..
            } => [expression.as_ref(), outfit.as_ref(), pose.as_ref()],
            Directive::Prop { key, .. } => [key.as_ref(), None, None],
            Directive::Bgm { key, next, .. } => [Some(key), next.as_ref(), None],
            Directive::Video { key, .. }
            | Directive::Bgs { key, .. }
            | Directive::Se { key, .. }
            | Directive::Voice { key, .. } => [Some(key), None, None],
            _ => [None; 3],
        }
    }

    fn names_mut(&mut self) -> [Option<&mut String>; 3] {
        match self {
            Directive::Bg {
                key, transition, ..
            }
            | Directive::Cg {
                key, transition, ..
            } => {
                let mask = transition.as_mut().and_then(|change| change.mask.as_mut());
                [Some(key), mask, None]
            }
            Directive::Show {
                expression,
                outfit,
                pose,
                ..
            } => [expression.as_mut(), outfit.as_mut(), pose.as_mut()],
            Directive::Prop { key, .. } => [key.as_mut(), None, None],
            Directive::Bgm { key, next, .. } => [Some(key), next.as_mut(), None],
            Directive::Video { key, .. }
            | Directive::Bgs { key, .. }
            | Directive::Se { key, .. }
            | Directive::Voice { key, .. } => [Some(key), None, None],
            _ => [None, None, None],
        }
    }

    /// The directive with what `value` gives for each variable in its names.
    pub fn filled(&self, mut value: impl FnMut(&str) -> String) -> Cow<'_, Self> {
        let open = |name: &&String| name.contains("{{");
        if !self.names().iter().flatten().any(open) {
            return Cow::Borrowed(self);
        }
        let mut filled = self.clone();
        for name in filled.names_mut().into_iter().flatten() {
            *name = fill_name(name, &mut value).into_owned();
        }
        Cow::Owned(filled)
    }

    /// The directives it stands for: itself, unless it is the project's own.
    pub fn parts(&self) -> &[Directive] {
        match self {
            Directive::Custom(custom) => &custom.body,
            directive => std::slice::from_ref(directive),
        }
    }

    /// Whether the directive stops the story for the player: a timed wait, a
    /// suspended call of the game's own TSX, or a video that plays once. One of
    /// the project's own never counts as one, though [parts](Self::parts) of it
    /// may.
    pub fn is_beat(&self) -> bool {
        match self {
            Directive::Wait { .. } | Directive::Call(_) => true,
            Directive::Video { looped, .. } => *looped != Some(true),
            _ => false,
        }
    }

    /// Whether the directive only stages (visuals, audio, HUD), so it may be
    /// used as a mid-line cue.
    pub fn is_staging(&self) -> bool {
        match self {
            Directive::Bg { .. }
            | Directive::Cg { .. }
            | Directive::Show { .. }
            | Directive::Move { .. }
            | Directive::Hide { .. }
            | Directive::Prop { .. }
            | Directive::Animate { .. }
            | Directive::Camera { .. }
            | Directive::Fx { .. }
            | Directive::Bgm { .. }
            | Directive::Bgs { .. }
            | Directive::Se { .. }
            | Directive::Voice { .. }
            | Directive::Stop { .. }
            | Directive::Hud { .. } => true,
            Directive::Video { looped, .. } => *looped == Some(true),
            Directive::Custom(custom) => custom.body.iter().all(Directive::is_staging),
            Directive::Mode { .. }
            | Directive::Wait { .. }
            | Directive::Set { .. }
            | Directive::Local { .. }
            | Directive::Random { .. }
            | Directive::Jump(_)
            | Directive::Call(_)
            | Directive::CallLabel(_)
            | Directive::Ending { .. }
            | Directive::Return { .. } => false,
        }
    }
}

/// The transition that follows a grayscale picture: what is black there
/// changes first, what is white last.
pub const RULE: &str = "rule";
/// Names of the `@bg` and `@cg` transitions that every game has. A game adds
/// its own as `assets/transitions/<name>.wgsl`.
pub const TRANSITIONS: [&str; 7] = [
    "none",
    "dissolve",
    "fade_black",
    "fade_white",
    "wipe_left",
    "blinds",
    RULE,
];
/// Names of the animations things and characters come and go with.
pub const SPRITE_ANIMATIONS: [&str; 7] = [
    "none",
    "fade",
    "slide_left",
    "slide_right",
    "slide_up",
    "slide_down",
    "pop",
];
/// Names of the `@fx` screen effects that every game has. A game adds its own
/// as `assets/effects/<name>.wgsl` or `assets/particles/<name>.yaml`.
pub const EFFECTS: [&str; 9] = [
    "sepia", "blur", "flash", "vignette", "glitch", "rain", "snow", "sakura", "dust",
];
/// Those of them that can be on one character or prop: the others fall or lie
/// over the whole stage.
pub const SPRITE_EFFECTS: [&str; 4] = ["sepia", "blur", "flash", "glitch"];
/// How a character or a prop lies over what is behind it.
pub const BLENDS: [&str; 4] = ["normal", "add", "multiply", "screen"];
/// The `tint` that is none.
pub const NO_TINT: &str = "none";
/// Names of `@move` easing curves.
pub const EASINGS: [&str; 6] = [
    "linear",
    "ease",
    "ease_in",
    "ease_out",
    "ease_in_out",
    "spring",
];
