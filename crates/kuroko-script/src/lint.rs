//! Lints that need only one scene.

use crate::{
    ast::{Block, BlockKind, Dialogue, DialogueMode, Inline, InlineKind, SceneAst},
    diagnostic::{Code, Diagnostic},
    span::LineIndex,
};

/// Limits of the single-file lints.
#[derive(Debug, Clone, Copy)]
pub struct LintConfig {
    /// The widest text one dialogue box holds comfortably, in half-width
    /// columns: a CJK character counts as two. NVL pages hold twice as much.
    pub max_beat_width: usize,
}

impl Default for LintConfig {
    fn default() -> Self {
        // Four lines of about 32 CJK or 64 Latin characters.
        Self {
            max_beat_width: 256,
        }
    }
}

/// Lints the scene `ast` parsed from `source`, the content of `file`.
pub fn lint_scene(
    file: &str,
    source: &str,
    ast: &SceneAst,
    config: &LintConfig,
) -> Vec<Diagnostic> {
    let index = LineIndex::new(source);
    let mode = ast
        .frontmatter
        .as_ref()
        .and_then(|f| f.default_mode)
        .unwrap_or_default();
    let limit = match mode {
        DialogueMode::Adv => config.max_beat_width,
        DialogueMode::Nvl => config.max_beat_width * 2,
    };
    let mut diagnostics = Vec::new();
    for label in &ast.labels {
        visit(&label.body, &mut |block| {
            let text = match &block.kind {
                BlockKind::Dialogue(Dialogue { text, .. }) | BlockKind::Narration(text) => text,
                _ => return,
            };
            let width = inline_width(text);
            if width > limit {
                let message =
                    format!("the beat is {width} columns wide; a dialogue box holds about {limit}");
                diagnostics.push(
                    Diagnostic::new(Code::LongBeat, file, source, &index, *block.span, message)
                        .with_help("split it into several paragraphs"),
                );
            }
        });
    }
    diagnostics
}

fn visit(blocks: &[Block], f: &mut impl FnMut(&Block)) {
    for block in blocks {
        f(block);
        if let BlockKind::If(block) = &block.kind {
            for branch in &block.branches {
                visit(&branch.body, f);
            }
        }
    }
}

/// A variable's value is unknown here; names are the usual case.
const VARIABLE_WIDTH: usize = 6;

fn inline_width(inlines: &[Inline]) -> usize {
    inlines
        .iter()
        .map(|inline| match &inline.kind {
            InlineKind::Text(text) | InlineKind::Ruby { base: text, .. } => display_width(text),
            InlineKind::Var(_) => VARIABLE_WIDTH,
            InlineKind::Speed(_, children)
            | InlineKind::Size(_, children)
            | InlineKind::Color(_, children)
            | InlineKind::Shake(children)
            | InlineKind::Wave(children) => inline_width(children),
            InlineKind::Pause(_)
            | InlineKind::NoWait
            | InlineKind::Do(_)
            | InlineKind::Comment(_) => 0,
        })
        .sum()
}

/// The width of `text` in half-width columns: East Asian wide characters take two.
pub fn display_width(text: &str) -> usize {
    text.chars()
        .map(|c| match u32::from(c) {
            0x0A => 0,
            0x1100..=0x115F
            | 0x2E80..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE6F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1FAFF
            | 0x20000..=0x3FFFD => 2,
            _ => 1,
        })
        .sum()
}
