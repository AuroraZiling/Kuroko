//! Lines as the typewriter shows them: runs of styled text and marks between
//! characters.

use kuroko_script::ast::{Action, Inline, InlineKind};
use serde::{Deserialize, Serialize};

/// Text of one style.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextRun {
    /// The text, with variables filled in.
    pub text: String,
    /// A factor on the typewriter's speed.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub speed: f64,
    /// A factor on the text size.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub size: f64,
    /// The color, `#rrggbb`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Whether the text shakes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shake: bool,
    /// Whether the text waves.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wave: bool,
    /// The annotation over the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ruby: Option<String>,
    /// Whether the text is bold.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bold: bool,
    /// Whether the text is slanted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    /// The font, one of the theme's `fonts` by name; that of the other text
    /// where the theme does not have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    /// The entry of the glossary the text leads to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub term: Option<String>,
}

fn one() -> f64 {
    1.0
}

#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes a reference"
)]
fn is_one(value: &f64) -> bool {
    *value == 1.0
}

/// Something that happens between two characters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextMark {
    /// How many characters (Unicode scalar values) come before it.
    pub at: usize,
    /// What happens.
    #[serde(flatten)]
    pub kind: TextMarkKind,
}

/// The kinds of [`TextMark`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TextMarkKind {
    /// The typewriter pauses: for `ms`, or for the player's click.
    Pause {
        /// Milliseconds; `None` waits for the player.
        ms: Option<u32>,
    },
    /// The next staging cue of the line fires.
    Cue,
}

/// A line taken apart.
#[derive(Debug, Default)]
pub(crate) struct Flat<'a> {
    pub(crate) runs: Vec<TextRun>,
    pub(crate) marks: Vec<TextMark>,
    /// The staging of each [`TextMarkKind::Cue`], in order.
    pub(crate) cues: Vec<&'a [Action]>,
    /// Whether the line goes on by itself.
    pub(crate) no_wait: bool,
    length: usize,
}

/// Takes `inlines` apart; `variable` gives the text of `{{path}}`.
pub(crate) fn flatten<'a>(
    inlines: &'a [Inline],
    variable: &mut dyn FnMut(&str) -> String,
) -> Flat<'a> {
    let style = TextRun {
        text: String::new(),
        speed: 1.0,
        size: 1.0,
        color: None,
        shake: false,
        wave: false,
        ruby: None,
        bold: false,
        italic: false,
        font: None,
        term: None,
    };
    let mut flat = Flat::default();
    flat.push(inlines, &style, variable);
    flat
}

impl<'a> Flat<'a> {
    fn push(
        &mut self,
        inlines: &'a [Inline],
        style: &TextRun,
        variable: &mut dyn FnMut(&str) -> String,
    ) {
        for inline in inlines {
            let mut style = style.clone();
            let children = match &inline.kind {
                InlineKind::Text(text) => {
                    self.text(text, style);
                    continue;
                }
                InlineKind::Var(path) => {
                    self.text(&variable(path), style);
                    continue;
                }
                InlineKind::Ruby { base, text } => {
                    style.ruby = Some(text.clone());
                    self.text(base, style);
                    continue;
                }
                InlineKind::Term { key, text } => {
                    style.term = Some(key.clone());
                    self.text(text, style);
                    continue;
                }
                InlineKind::Pause(ms) => {
                    self.mark(TextMarkKind::Pause { ms: *ms });
                    continue;
                }
                InlineKind::Do(actions) => {
                    self.mark(TextMarkKind::Cue);
                    self.cues.push(actions);
                    continue;
                }
                InlineKind::NoWait => {
                    self.no_wait = true;
                    continue;
                }
                InlineKind::Comment(_) => continue,
                InlineKind::Speed(factor, children) => {
                    style.speed *= factor;
                    children
                }
                InlineKind::Size(factor, children) => {
                    style.size *= factor;
                    children
                }
                InlineKind::Color(color, children) => {
                    style.color = Some(color.clone());
                    children
                }
                InlineKind::Shake(children) => {
                    style.shake = true;
                    children
                }
                InlineKind::Wave(children) => {
                    style.wave = true;
                    children
                }
                InlineKind::Bold(children) => {
                    style.bold = true;
                    children
                }
                InlineKind::Italic(children) => {
                    style.italic = true;
                    children
                }
                InlineKind::Font(name, children) => {
                    style.font = Some(name.clone());
                    children
                }
            };
            self.push(children, &style, variable);
        }
    }

    fn mark(&mut self, kind: TextMarkKind) {
        self.marks.push(TextMark {
            at: self.length,
            kind,
        });
    }

    fn text(&mut self, text: &str, style: TextRun) {
        if text.is_empty() {
            return;
        }
        self.length += text.chars().count();
        if let Some(last) = self.runs.last_mut()
            && last.ruby.is_none()
            && (TextRun {
                text: String::new(),
                ..last.clone()
            }) == style
        {
            last.text.push_str(text);
            return;
        }
        self.runs.push(TextRun {
            text: text.to_owned(),
            ..style
        });
    }
}

/// The text of `runs` without style.
pub(crate) fn plain(runs: &[TextRun]) -> String {
    runs.iter().map(|run| run.text.as_str()).collect()
}
