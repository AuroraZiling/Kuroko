//! Scenes as documents of the visual editor, and back.
//!
//! The visual editor works on a flat list of blocks: headings, lines, cards
//! and menus in the order they are written, with `@if`, `@elif`, `@else` and
//! `@endif` as cards of their own. [`Doc::read`] makes that list from the
//! syntax tree, and [`Doc::merge`] puts an edited list back into the source:
//! blocks that were not edited keep their source byte for byte, and only the
//! others are written anew, in the formatter's form.
//!
//! What the editor cannot show as text with marks, such as a tag inside a tag
//! of its own kind, and what does not parse, is a [`Block::Raw`] with its
//! source.

use kuroko_script::{
    Shorthands,
    ast::{self, BlockKind, Inline, InlineKind, SceneAst},
    format_directive, format_expr, format_inlines, format_scene, parse_scene_with, parse_text_with,
};
use serde_json::{Map, Value, json};

use crate::card::{as_written, seconds};

/// A scene as the visual editor shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doc {
    /// The blocks, in order.
    pub blocks: Vec<DocBlock>,
}

/// A block with what is not content.
#[derive(Debug, Clone)]
pub struct DocBlock {
    /// The frozen beat id.
    pub id: Option<String>,
    /// Whether a blank line is wanted before it.
    pub gap: bool,
    /// The content.
    pub kind: Block,
}

/// Blank lines are not content.
impl PartialEq for DocBlock {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id && self.kind == other.kind
    }
}

/// The kinds of blocks.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    /// The YAML header, with its text.
    Header(String),
    /// `## id | Title`.
    Label {
        /// The label's id.
        id: String,
        /// Its title, empty for none.
        title: String,
    },
    /// A comment on lines of its own.
    Comment(String),
    /// A line someone speaks.
    Dialogue {
        /// Who, how and with which voice.
        speaker: Speaker,
        /// What is said.
        text: Vec<Leaf>,
    },
    /// A paragraph.
    Narration(Vec<Leaf>),
    /// A line starting with `@`, as the formatter writes it.
    Card {
        /// The line, without a comment at its end.
        source: String,
        /// The comment at its end.
        trailing: Option<String>,
    },
    /// A menu.
    Choice {
        /// Its options.
        options: Vec<DocOption>,
        /// How long the player has, as the script writes it. The option that is
        /// taken then says so itself.
        timeout: Option<String>,
        /// The comment at the end of the `@choice` line.
        trailing: Option<String>,
    },
    /// Source that is shown as it is.
    Raw(String),
}

/// Who speaks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Speaker {
    /// The id, name or alias.
    pub name: String,
    /// The name shown instead.
    pub display_as: Option<String>,
    /// The expression they change to.
    pub expression: Option<String>,
    /// The voice clip.
    pub voice: Option<String>,
}

/// An option of a menu. Conditions and actions are their source.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DocOption {
    /// The option's text.
    pub text: Vec<Leaf>,
    /// The comments on the lines before it.
    pub leading: Vec<String>,
    /// `[if: ...]`
    pub condition: Option<String>,
    /// `[disabled_if: ...]`
    pub disabled_if: Option<String>,
    /// The hint of a disabled option.
    pub hint: Option<String>,
    /// What follows the arrow.
    pub actions: String,
    /// The comment at the end of its line.
    pub trailing: Option<String>,
    /// Whether it is the one that is taken when the time is over.
    pub fallback: bool,
}

/// A piece of inline content without children.
#[derive(Debug, Clone, PartialEq)]
pub struct Leaf {
    /// What it is.
    pub kind: LeafKind,
    /// The tags around it.
    pub marks: Marks,
}

/// The kinds of leaves.
#[derive(Debug, Clone, PartialEq)]
pub enum LeafKind {
    /// Literal text.
    Text(String),
    /// A line break in the paragraph.
    Break,
    /// A tag without content, such as `{w=0.3}` or `{{player.name}}`, with its
    /// source.
    Tag(String),
}

/// The tags around a leaf, from the outermost to the innermost.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Marks {
    /// `{speed=0.5}`
    pub speed: Option<f64>,
    /// `{size=1.2}`
    pub size: Option<f64>,
    /// `{color=#hex}`
    pub color: Option<String>,
    /// `{font=letter}`
    pub font: Option<String>,
    /// `{b}`
    pub bold: bool,
    /// `{i}`
    pub italic: bool,
    /// `{shake}`
    pub shake: bool,
    /// `{wave}`
    pub wave: bool,
}

/// How many kinds of marks there are.
const MARKS: usize = 8;

/// A document with where each of its blocks is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The document.
    pub doc: Doc,
    /// Byte ranges in the source, by block. A block without content has none.
    pub spans: Vec<Option<(usize, usize)>>,
}

/// What merging an edited document gave.
#[derive(Debug, Clone, PartialEq)]
pub struct Merged {
    /// The new source.
    pub text: String,
    /// Where each block of the document is in it.
    pub spans: Vec<Option<(usize, usize)>>,
}

/// A block of a source with its bytes.
struct Segment {
    block: DocBlock,
    /// How many `@if` it is inside of.
    depth: usize,
    /// Its lines, without the blank ones around them.
    start: usize,
    end: usize,
    /// Where its content starts, after its frozen id.
    content: usize,
}

impl Doc {
    /// The document of `source`, whose lines end in `\n`. `own` are the
    /// project's directives, here and below.
    pub fn read(source: &str, own: &Shorthands) -> Placed {
        let (segments, _) = segments(source, own);
        Placed {
            spans: segments
                .iter()
                .map(|segment| Some((segment.content, segment.end)))
                .collect(),
            doc: Self {
                blocks: segments.into_iter().map(|segment| segment.block).collect(),
            },
        }
    }

    /// How many `@if` each block is inside of; the cards of an `@if` are as
    /// deep as the `@if` itself.
    pub fn depths(&self) -> Vec<usize> {
        let mut depth = 0_usize;
        let deep = |block: &DocBlock| {
            let marker = block.kind.branch();
            if marker.is_some_and(|marker| marker != Branch::If) {
                depth = depth.saturating_sub(1);
            }
            let at = depth;
            if marker.is_some_and(|marker| marker != Branch::Endif) {
                depth += 1;
            }
            at
        };
        self.blocks.iter().map(deep).collect()
    }

    /// `source` with this document in place of its own.
    pub fn merge(&self, source: &str, own: &Shorthands) -> Merged {
        let (old, canonical) = segments(source, own);
        let source = canonical.as_deref().unwrap_or(source);
        let depths = self.depths();
        let kept = align(&old, &self.blocks);
        let origins = origins(&kept, old.len());
        let mut out = String::new();
        let mut spans = Vec::with_capacity(self.blocks.len());
        // The last block written.
        let mut last: Option<usize> = None;
        for (i, block) in self.blocks.iter().enumerate() {
            let depth = depths[i];
            let same = kept[i];
            let text = match same {
                Some(same) if old[same].depth == depth => {
                    source[old[same].start..old[same].end].to_owned()
                }
                _ => block.write(depth, own),
            };
            if text.is_empty() {
                spans.push(None);
                continue;
            }
            match last {
                None => match same {
                    Some(0) => out.push_str(&source[..old[0].start]),
                    _ => out.push_str(bom(source)),
                },
                Some(before) => {
                    let canonical = match needs_blank(&self.blocks[before], block) {
                        true => "\n\n",
                        false => "\n",
                    };
                    // Neighbors stay as far apart as they were.
                    let between = match (origins[before], origins[i]) {
                        (Some(was), Some(is)) if was + 1 == is => {
                            // A line that became a card stands with the cards.
                            let closer = !needs_blank(&self.blocks[before], block)
                                && needs_blank(&old[was].block, &old[is].block);
                            (!closer).then(|| &source[old[was].end..old[is].start])
                        }
                        _ => None,
                    };
                    let known = kept[before].is_some() && same.is_some();
                    out.push_str(match between {
                        Some(between) if known || between.contains(canonical) => between,
                        _ => canonical,
                    });
                }
            }
            let start = out.len();
            out.push_str(&text);
            let id = block.id.is_some() && !matches!(block.kind, Block::Comment(_));
            let content = match text.find('\n').filter(|_| id) {
                Some(line) => {
                    let rest = &text[line + 1..];
                    line + 1 + (rest.len() - rest.trim_start().len())
                }
                None => text.len() - text.trim_start().len(),
            };
            spans.push(Some((start + content, out.len())));
            last = Some(i);
        }
        match last {
            Some(last) if origins[last] == Some(old.len().wrapping_sub(1)) => {
                out.push_str(&source[old[old.len() - 1].end..]);
            }
            Some(_) => out.push('\n'),
            None => {}
        }
        Merged { text: out, spans }
    }
}

fn bom(source: &str) -> &str {
    let end = source.len() - source.trim_start_matches('\u{feff}').len();
    &source[..end]
}

/// Which old block each new one is: the longest common subsequence.
fn align(old: &[Segment], new: &[DocBlock]) -> Vec<Option<usize>> {
    let mut kept = vec![None; new.len()];
    let same = |a: usize, b: usize| old[a].block == new[b];
    let mut head = 0;
    while head < old.len().min(new.len()) && same(head, head) {
        kept[head] = Some(head);
        head += 1;
    }
    let mut tail = 0;
    while tail < (old.len() - head).min(new.len() - head)
        && same(old.len() - 1 - tail, new.len() - 1 - tail)
    {
        tail += 1;
        kept[new.len() - tail] = Some(old.len() - tail);
    }
    let (rows, columns) = (old.len() - head - tail, new.len() - head - tail);
    /// Beyond this many comparisons the changed part is written anew.
    const LIMIT: usize = 4_000_000;
    if rows == 0 || columns == 0 || rows * columns > LIMIT {
        return kept;
    }
    // `lengths[a][b]`: the longest common subsequence from row a and column b on.
    let width = columns + 1;
    let mut lengths = vec![0_u32; (rows + 1) * width];
    for a in (0..rows).rev() {
        for b in (0..columns).rev() {
            lengths[a * width + b] = if same(head + a, head + b) {
                lengths[(a + 1) * width + b + 1] + 1
            } else {
                lengths[(a + 1) * width + b].max(lengths[a * width + b + 1])
            };
        }
    }
    let (mut a, mut b) = (0, 0);
    while a < rows && b < columns {
        if same(head + a, head + b) {
            kept[head + b] = Some(head + a);
            (a, b) = (a + 1, b + 1);
        } else if lengths[(a + 1) * width + b] >= lengths[a * width + b + 1] {
            a += 1;
        } else {
            b += 1;
        }
    }
    kept
}

/// Which old block each new one is or took the place of.
fn origins(kept: &[Option<usize>], old: usize) -> Vec<Option<usize>> {
    let mut origins = kept.to_vec();
    let mut start = 0;
    while let Some(length) = kept[start..].iter().position(Option::is_none) {
        let first = start + length;
        let end = kept[first..]
            .iter()
            .position(Option::is_some)
            .map_or(kept.len(), |length| first + length);
        let from = first
            .checked_sub(1)
            .and_then(|before| kept[before])
            .map_or(0, |before| before + 1);
        let to = kept.get(end).copied().flatten().unwrap_or(old);
        // As many as before: each was edited where it is.
        if to - from == end - first {
            for (at, origin) in (from..).zip(&mut origins[first..end]) {
                *origin = Some(at);
            }
        }
        start = end;
    }
    origins
}

/// Whether a blank line separates `block` from the one before it.
fn needs_blank(before: &DocBlock, block: &DocBlock) -> bool {
    let paragraph = matches!(
        before.kind,
        Block::Dialogue { .. } | Block::Narration(_) | Block::Raw(_)
    );
    // Without one, a paragraph after a paragraph would go on with it, and the
    // lines after a menu would be its options.
    let menu =
        matches!(before.kind, Block::Choice { .. }) && !matches!(block.kind, Block::Comment(_));
    let heading = matches!(before.kind, Block::Header(_) | Block::Label { .. })
        || matches!(block.kind, Block::Label { .. });
    let branch = before.kind.branch();
    let branch = branch.is_some_and(|branch| branch != Branch::Endif);
    let closes = block.kind.branch();
    let closes = closes.is_some_and(|branch| branch != Branch::If);
    heading || menu || (!branch && ((paragraph && !closes) || block.gap))
}

/// The cards that shape an `@if`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Branch {
    If,
    Elif,
    Else,
    Endif,
}

impl Block {
    fn branch(&self) -> Option<Branch> {
        let Self::Card { source, .. } = self else {
            return None;
        };
        match source.split_whitespace().next()? {
            "@if" => Some(Branch::If),
            "@elif" => Some(Branch::Elif),
            "@else" => Some(Branch::Else),
            "@endif" => Some(Branch::Endif),
            _ => None,
        }
    }
}

// Reading

/// The blocks of `source`. Where they do not follow each other, as when a
/// comment stands between a frozen id and its beat, they are those of its
/// canonical form, which comes along.
fn segments(source: &str, own: &Shorthands) -> (Vec<Segment>, Option<String>) {
    let ast = parse_scene_with("", source, own).ast;
    if let Some(segments) = segments_of(source, &ast) {
        return (segments, None);
    }
    let canonical = format_scene(&ast);
    let ast = parse_scene_with("", &canonical, own).ast;
    let segments = segments_of(&canonical, &ast).unwrap_or_default();
    (segments, Some(canonical))
}

fn segments_of(source: &str, ast: &SceneAst) -> Option<Vec<Segment>> {
    let mut reader = Reader {
        source,
        depth: 0,
        segments: Vec::new(),
        in_order: true,
    };
    if let Some(header) = &ast.frontmatter {
        reader.push(
            Block::Header(header.raw.clone()),
            None,
            false,
            (header.span.start, header.span.end),
        );
    }
    reader.blocks(&ast.preamble);
    for label in &ast.labels {
        if !label.implicit {
            let block = Block::Label {
                id: label.id.clone(),
                title: label.title.clone().unwrap_or_default(),
            };
            reader.push(block, None, true, (label.span.start, label.span.end));
        }
        reader.blocks(&label.body);
    }
    if !reader.in_order {
        return None;
    }
    // Each block ends where the next one starts, so that nothing is lost.
    let mut segments = reader.segments;
    for i in 0..segments.len() {
        let next = segments.get(i + 1).map_or(source.len(), |next| next.start);
        let text = &source[segments[i].start..next];
        segments[i].end = segments[i].start + text.trim_end().len();
    }
    Some(segments)
}

struct Reader<'a> {
    source: &'a str,
    depth: usize,
    segments: Vec<Segment>,
    in_order: bool,
}

impl Reader<'_> {
    fn push(
        &mut self,
        kind: Block,
        id: Option<&ast::BeatId>,
        gap: bool,
        (start, end): (usize, usize),
    ) {
        let first = id.map_or(start, |id| id.span.start);
        let line = self.source[..first]
            .rfind('\n')
            .map_or(bom(self.source).len(), |newline| newline + 1);
        if self
            .segments
            .last()
            .is_some_and(|last| last.end > line || last.start >= line)
        {
            self.in_order = false;
        }
        self.segments.push(Segment {
            block: DocBlock {
                id: id.map(|id| id.id.clone()),
                gap,
                kind,
            },
            depth: self.depth,
            start: line,
            end,
            content: start,
        });
    }

    fn blocks(&mut self, blocks: &[ast::Block]) {
        for block in blocks {
            self.block(block);
        }
    }

    fn block(&mut self, block: &ast::Block) {
        let span = (block.span.start, block.span.end);
        let gap = *block.blank_before;
        let id = block.id.as_ref();
        let raw = || Block::Raw(lines_of(&self.source[span.0..span.1]));
        let kind = match &block.kind {
            BlockKind::Comment(text) => Block::Comment(text.clone()),
            BlockKind::Directive(directive) => Block::Card {
                source: as_written(directive, &self.source[span.0..span.1]),
                trailing: block.trailing_comment.clone(),
            },
            BlockKind::Dialogue(line) => match leaves(&line.text) {
                Some(text) => Block::Dialogue {
                    speaker: Speaker {
                        name: line.speaker.clone(),
                        display_as: line.display_as.clone(),
                        expression: line.expression.clone(),
                        voice: line.voice.clone(),
                    },
                    text,
                },
                None => raw(),
            },
            BlockKind::Narration(text) => leaves(text).map_or_else(raw, Block::Narration),
            BlockKind::Choice(choice) => {
                let options: Option<Vec<_>> = choice.options.iter().map(option).collect();
                let limit = choice.limit;
                match options {
                    Some(mut options) => {
                        let taken = limit.and_then(|limit| options.get_mut(limit.default));
                        if let Some(taken) = taken {
                            taken.fallback = true;
                        }
                        Block::Choice {
                            options,
                            timeout: limit.map(|limit| seconds(limit.timeout_ms)),
                            trailing: block.trailing_comment.clone(),
                        }
                    }
                    None => raw(),
                }
            }
            BlockKind::Invalid(text) => Block::Raw(lines_of(text)),
            BlockKind::If(branches) => {
                self.branches(branches, gap, span.1);
                return;
            }
        };
        self.push(kind, id, gap, span);
    }

    fn branches(&mut self, block: &ast::IfBlock, gap: bool, end: usize) {
        for (i, branch) in block.branches.iter().enumerate() {
            let source = match (&branch.condition, i) {
                (Some(condition), 0) => format!("@if {}", format_expr(condition)),
                (Some(condition), _) => format!("@elif {}", format_expr(condition)),
                (None, _) => "@else".to_owned(),
            };
            let card = Block::Card {
                source,
                trailing: branch.trailing_comment.clone(),
            };
            let span = (branch.span.start, branch.span.end);
            self.push(card, None, gap && i == 0, span);
            self.depth += 1;
            self.blocks(&branch.body);
            self.depth -= 1;
        }
        // The block ends with the line of its `@endif`.
        let line = self.source[..end]
            .rfind('\n')
            .map_or(0, |newline| newline + 1);
        let card = Block::Card {
            source: "@endif".to_owned(),
            trailing: block.end_comment.clone(),
        };
        let start = end - self.source[line..end].trim_start().len();
        self.push(card, None, false, (start, end));
    }
}

/// `text` without the indentation of its lines, which the parser ignores.
fn lines_of(text: &str) -> String {
    let lines: Vec<_> = text.lines().map(str::trim).collect();
    lines.join("\n")
}

fn option(option: &ast::ChoiceOption) -> Option<DocOption> {
    let actions: Vec<_> = option
        .actions
        .iter()
        .map(|action| format_directive(&action.directive))
        .collect();
    let disabled = option.disabled_if.as_ref();
    Some(DocOption {
        text: leaves(&option.label)?,
        leading: option.leading_comments.clone(),
        condition: option.condition.as_ref().map(format_expr),
        disabled_if: disabled.map(|disabled| format_expr(&disabled.condition)),
        hint: disabled.and_then(|disabled| disabled.hint.clone()),
        actions: actions.join("; "),
        trailing: option.trailing_comment.clone(),
        fallback: false,
    })
}

/// Inline content as leaves with marks; `None` where a tag is inside one of
/// its own kind, which marks cannot say.
fn leaves(inlines: &[Inline]) -> Option<Vec<Leaf>> {
    let mut leaves = Vec::new();
    flatten(inlines, &Marks::default(), &mut leaves)?;
    Some(leaves)
}

fn flatten(inlines: &[Inline], marks: &Marks, out: &mut Vec<Leaf>) -> Option<()> {
    let leaf = |kind| Leaf {
        kind,
        marks: marks.clone(),
    };
    for inline in inlines {
        let mut inner = marks.clone();
        let children = match &inline.kind {
            InlineKind::Text(text) => {
                for (i, line) in text.split('\n').enumerate() {
                    if i > 0 {
                        out.push(leaf(LeafKind::Break));
                    }
                    if !line.is_empty() {
                        out.push(leaf(LeafKind::Text(line.to_owned())));
                    }
                }
                continue;
            }
            InlineKind::Speed(factor, children) => {
                inner.speed = marks.speed.is_none().then_some(Some(*factor))?;
                children
            }
            InlineKind::Size(factor, children) => {
                inner.size = marks.size.is_none().then_some(Some(*factor))?;
                children
            }
            InlineKind::Color(color, children) => {
                inner.color = marks.color.is_none().then(|| Some(color.clone()))?;
                children
            }
            InlineKind::Font(font, children) => {
                inner.font = marks.font.is_none().then(|| Some(font.clone()))?;
                children
            }
            InlineKind::Bold(children) => {
                inner.bold = (!marks.bold).then_some(true)?;
                children
            }
            InlineKind::Italic(children) => {
                inner.italic = (!marks.italic).then_some(true)?;
                children
            }
            InlineKind::Shake(children) => {
                inner.shake = (!marks.shake).then_some(true)?;
                children
            }
            InlineKind::Wave(children) => {
                inner.wave = (!marks.wave).then_some(true)?;
                children
            }
            InlineKind::Pause(_)
            | InlineKind::NoWait
            | InlineKind::Ruby { .. }
            | InlineKind::Term { .. }
            | InlineKind::Do(_)
            | InlineKind::Var(_)
            | InlineKind::Comment(_) => {
                let source = format_inlines(std::slice::from_ref(inline));
                out.push(leaf(LeafKind::Tag(source)));
                continue;
            }
        };
        // A tag around nothing would be lost.
        if children.is_empty() {
            return None;
        }
        flatten(children, &inner, out)?;
    }
    Some(())
}

// Writing

impl DocBlock {
    /// The block's lines, indented; empty for one without content.
    fn write(&self, depth: usize, own: &Shorthands) -> String {
        let comment = |comment: &Option<String>| match comment {
            Some(comment) => format!(" <!-- {} -->", uncommented(comment)),
            None => String::new(),
        };
        let text = match &self.kind {
            Block::Header(raw) if raw.is_empty() => "---\n---".to_owned(),
            // The header's indentation is YAML's.
            Block::Header(raw) => return format!("---\n{raw}\n---"),
            Block::Label { id, title } if title.is_empty() => format!("## {id}"),
            Block::Label { id, title } => format!("## {id} | {title}"),
            Block::Comment(text) if text.trim().is_empty() => return String::new(),
            Block::Comment(text) => format!("<!-- {} -->", uncommented(text)),
            Block::Dialogue { speaker, text } => {
                let line = write_leaves(text, Position::Line, own);
                format!("{} {line}", speaker.write()).trim_end().to_owned()
            }
            Block::Narration(text) => write_leaves(text, Position::Paragraph, own),
            Block::Card { source, trailing } => format!("{source}{}", comment(trailing)),
            Block::Choice {
                options,
                timeout,
                trailing,
            } => {
                let options = options.iter().filter(|option| !option.is_empty(own));
                let taken = options.clone().position(|option| option.fallback);
                let limit = timeout.as_ref().map_or_else(String::new, |timeout| {
                    // The option that was taken is gone.
                    let taken = taken.unwrap_or_default() + 1;
                    format!(" timeout={timeout} default={taken}")
                });
                let mut lines = vec![format!("@choice{limit}{}", comment(trailing))];
                for option in options {
                    for leading in &option.leading {
                        lines.push(format!("<!-- {} -->", uncommented(leading)));
                    }
                    let written = option.write(own);
                    lines.push(format!("{written}{}", comment(&option.trailing)));
                }
                if lines.len() == 1 {
                    return String::new();
                }
                lines.join("\n")
            }
            Block::Raw(text) => text.clone(),
        };
        if text.trim().is_empty() {
            return String::new();
        }
        let indent = "  ".repeat(depth);
        let mut lines = Vec::new();
        if let Some(id) = &self.id {
            lines.push(format!("{indent}<!-- @id {id} -->"));
        }
        // An empty line would end the paragraph.
        let filled = text.split('\n').filter(|line| !line.trim().is_empty());
        lines.extend(filled.map(|line| format!("{indent}{}", line.trim_end())));
        lines.join("\n")
    }
}

/// A comment's text with nothing in it that ends the comment.
fn uncommented(text: &str) -> String {
    text.trim().replace("-->", "-- >")
}

impl Speaker {
    fn write(&self) -> String {
        let mut head = format!("**{}**", self.name.replace("**", "").trim());
        if let Some(name) = &self.display_as {
            head.push_str(&format!(" as {}", quote(name)));
        }
        let voice = self.voice.as_ref().map(|key| format!("voice={key}"));
        let parts: Vec<_> = self.expression.iter().cloned().chain(voice).collect();
        if !parts.is_empty() {
            head.push_str(&format!(" ({})", parts.join(", ")));
        }
        head.push(':');
        head
    }
}

impl DocOption {
    /// Whether nothing is written in it yet, as in a paragraph without text.
    fn is_empty(&self, own: &Shorthands) -> bool {
        let text = write_leaves(&self.text, Position::Option, own);
        text.is_empty()
            && Self {
                text: Vec::new(),
                fallback: false,
                ..self.clone()
            } == Self::default()
    }

    fn write(&self, own: &Shorthands) -> String {
        let mut line = format!("- {}", write_leaves(&self.text, Position::Option, own));
        if let Some(condition) = &self.condition {
            line.push_str(&format!(" [if: {condition}]"));
        }
        if let Some(condition) = &self.disabled_if {
            line.push_str(&format!(" [disabled_if: {condition}"));
            if let Some(hint) = &self.hint {
                line.push_str(&format!(", hint: {}", quote(hint)));
            }
            line.push(']');
        }
        line.push_str(" ->");
        if !self.actions.is_empty() {
            line.push(' ');
            line.push_str(&self.actions);
        }
        line
    }
}

/// `text` as a string of the script language.
pub(crate) fn quote(text: &str) -> String {
    format_expr(&kuroko_script::Expr {
        kind: kuroko_script::expr::ExprKind::Literal(kuroko_script::Value::String(
            text.replace('\n', " "),
        )),
        span: Default::default(),
    })
}

/// Where inline text stands, which decides what the formatter escapes.
#[derive(Clone, Copy, PartialEq)]
enum Position {
    Paragraph,
    Line,
    Option,
}

fn write_leaves(leaves: &[Leaf], position: Position, own: &Shorthands) -> String {
    let inlines = nest(leaves, 0, own);
    let text = match position {
        Position::Paragraph => format_inlines(&inlines),
        Position::Line => kuroko_script::format_line(&inlines),
        Position::Option => kuroko_script::format_option_text(&inlines).replace('\n', " "),
    };
    text.trim().to_owned()
}

impl Marks {
    /// Whether the mark of rank `rank` is the same on both.
    fn agrees(&self, other: &Self, rank: usize) -> bool {
        match rank {
            0 => self.speed == other.speed,
            1 => self.size == other.size,
            2 => self.color == other.color,
            3 => self.font == other.font,
            4 => self.bold == other.bold,
            5 => self.italic == other.italic,
            6 => self.shake == other.shake,
            _ => self.wave == other.wave,
        }
    }

    /// `children` in the tag of rank `rank`, if there is one.
    fn wrap(&self, rank: usize, children: Vec<Inline>) -> Vec<Inline> {
        let kind = match (rank, self) {
            (
                0,
                Self {
                    speed: Some(to), ..
                },
            ) => InlineKind::Speed(*to, children),
            (1, Self { size: Some(to), .. }) => InlineKind::Size(*to, children),
            (
                2,
                Self {
                    color: Some(to), ..
                },
            ) => InlineKind::Color(to.clone(), children),
            (3, Self { font: Some(to), .. }) => InlineKind::Font(to.clone(), children),
            (4, Self { bold: true, .. }) => InlineKind::Bold(children),
            (5, Self { italic: true, .. }) => InlineKind::Italic(children),
            (6, Self { shake: true, .. }) => InlineKind::Shake(children),
            (7, Self { wave: true, .. }) => InlineKind::Wave(children),
            _ => return children,
        };
        vec![inline(kind)]
    }
}

/// Puts leaves back into tags.
fn nest(leaves: &[Leaf], rank: usize, own: &Shorthands) -> Vec<Inline> {
    if rank == MARKS {
        return leaves.iter().flat_map(|leaf| leaf.inlines(own)).collect();
    }
    leaves
        .chunk_by(|a, b| a.marks.agrees(&b.marks, rank))
        .flat_map(|run| run[0].marks.wrap(rank, nest(run, rank + 1, own)))
        .collect()
}

impl Leaf {
    fn inlines(&self, own: &Shorthands) -> Vec<Inline> {
        match &self.kind {
            LeafKind::Text(text) => vec![inline(InlineKind::Text(text.clone()))],
            LeafKind::Break => vec![inline(InlineKind::Text("\n".to_owned()))],
            LeafKind::Tag(source) => read_tag(source, own)
                .unwrap_or_else(|| vec![inline(InlineKind::Text(source.clone()))]),
        }
    }
}

fn inline(kind: InlineKind) -> Inline {
    Inline {
        kind,
        span: Default::default(),
    }
}

/// The one tag written in `source`.
pub(crate) fn read_tag(source: &str, own: &Shorthands) -> Option<Vec<Inline>> {
    // After a word, so that a comment is part of the paragraph.
    let parsed = parse_scene_with("", &format!("## x\n\nx{source}"), own);
    let block = parsed.ast.labels.first()?.body.first()?;
    let BlockKind::Narration(inlines) = &block.kind else {
        return None;
    };
    match &inlines[..] {
        [before, tag]
            if before.kind == InlineKind::Text("x".to_owned())
                && !matches!(tag.kind, InlineKind::Text(_)) =>
        {
            Some(vec![tag.clone()])
        }
        _ => None,
    }
}

// The editor's JSON

/// Why a document could not be read.
#[derive(Debug, thiserror::Error)]
#[error("the document has a `{0}` where none can be")]
pub struct DocError(String);

impl Doc {
    /// The document as the visual editor's JSON.
    pub fn to_json(&self) -> Value {
        let blocks: Vec<_> = self.blocks.iter().map(DocBlock::to_json).collect();
        node("doc", json!({}), blocks)
    }

    /// Reads the visual editor's JSON.
    pub fn from_json(value: &Value) -> Result<Self, DocError> {
        let blocks: Result<_, _> = children(value).iter().map(DocBlock::from_json).collect();
        Ok(Self { blocks: blocks? })
    }
}

fn node(name: &str, attrs: Value, content: Vec<Value>) -> Value {
    let mut node = Map::new();
    node.insert("type".to_owned(), json!(name));
    if attrs.as_object().is_some_and(|attrs| !attrs.is_empty()) {
        node.insert("attrs".to_owned(), attrs);
    }
    if !content.is_empty() {
        node.insert("content".to_owned(), Value::Array(content));
    }
    Value::Object(node)
}

fn children(value: &Value) -> &[Value] {
    value["content"].as_array().map_or(&[], Vec::as_slice)
}

/// A string attribute; empty ones are none.
fn text(attrs: &Value, key: &str) -> Option<String> {
    attrs[key]
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
}

impl DocBlock {
    pub(crate) fn to_json(&self) -> Value {
        let Self { id, gap, kind } = self;
        match kind {
            Block::Header(raw) => node("scene_header", json!({ "raw": raw }), Vec::new()),
            Block::Label { id, title } => node(
                "label_heading",
                json!({ "label": id, "title": title }),
                Vec::new(),
            ),
            Block::Comment(text) => node("comment_block", json!({ "gap": gap }), plain_nodes(text)),
            Block::Raw(text) => node(
                "raw_block",
                json!({ "id": id, "gap": gap }),
                plain_nodes(text),
            ),
            Block::Narration(text) => node(
                "narration_block",
                json!({ "id": id, "gap": gap }),
                leaf_nodes(text),
            ),
            Block::Dialogue { speaker, text } => {
                let attrs = json!({
                    "speaker": speaker.name,
                    "display_as": speaker.display_as,
                    "expression": speaker.expression,
                    "voice": speaker.voice,
                });
                let content = vec![
                    node("speaker", attrs, Vec::new()),
                    node("line", json!({}), leaf_nodes(text)),
                ];
                node("dialogue_block", json!({ "id": id, "gap": gap }), content)
            }
            Block::Card { source, trailing } => {
                let name = match source.starts_with("@call ") {
                    true => "call_block",
                    false => "directive_card",
                };
                let attrs = json!({ "id": id, "gap": gap, "source": source, "trailing": trailing });
                node(name, attrs, Vec::new())
            }
            Block::Choice {
                options,
                timeout,
                trailing,
            } => {
                let options = options.iter().map(DocOption::to_json).collect();
                let attrs =
                    json!({ "id": id, "gap": gap, "timeout": timeout, "trailing": trailing });
                node("choice_block", attrs, options)
            }
        }
    }

    fn from_json(value: &Value) -> Result<Self, DocError> {
        let attrs = &value["attrs"];
        let name = value["type"].as_str().unwrap_or_default();
        let kind = match name {
            "scene_header" => Block::Header(attrs["raw"].as_str().unwrap_or_default().to_owned()),
            "label_heading" => Block::Label {
                id: text(attrs, "label").unwrap_or_else(|| "label".to_owned()),
                title: text(attrs, "title").unwrap_or_default(),
            },
            "comment_block" => Block::Comment(plain_text(children(value))),
            "raw_block" => Block::Raw(plain_text(children(value))),
            "narration_block" => Block::Narration(read_leaves(children(value))?),
            "dialogue_block" => {
                let mut speaker = Speaker::default();
                let mut line = Vec::new();
                for child in children(value) {
                    let attrs = &child["attrs"];
                    match child["type"].as_str().unwrap_or_default() {
                        "speaker" => {
                            speaker = Speaker {
                                name: text(attrs, "speaker").unwrap_or_default(),
                                display_as: text(attrs, "display_as"),
                                expression: text(attrs, "expression"),
                                voice: text(attrs, "voice"),
                            };
                        }
                        "line" => line = read_leaves(children(child))?,
                        other => return Err(DocError(other.to_owned())),
                    }
                }
                Block::Dialogue {
                    speaker,
                    text: line,
                }
            }
            "directive_card" | "call_block" => Block::Card {
                source: text(attrs, "source").unwrap_or_default(),
                trailing: text(attrs, "trailing"),
            },
            "choice_block" => Block::Choice {
                options: children(value)
                    .iter()
                    .map(DocOption::from_json)
                    .collect::<Result<_, _>>()?,
                timeout: text(attrs, "timeout"),
                trailing: text(attrs, "trailing"),
            },
            other => return Err(DocError(other.to_owned())),
        };
        Ok(Self {
            id: text(attrs, "id"),
            gap: attrs["gap"].as_bool().unwrap_or(false),
            kind,
        })
    }
}

impl DocOption {
    fn to_json(&self) -> Value {
        let effect = json!({
            "condition": self.condition,
            "disabled_if": self.disabled_if,
            "hint": self.hint,
            "actions": self.actions,
        });
        let content = vec![
            node("option_text", json!({}), leaf_nodes(&self.text)),
            node("option_effect", effect, Vec::new()),
        ];
        let attrs = json!({
            "leading": self.leading,
            "trailing": self.trailing,
            "fallback": self.fallback,
        });
        node("choice_option", attrs, content)
    }

    fn from_json(value: &Value) -> Result<Self, DocError> {
        let attrs = &value["attrs"];
        let mut option = Self {
            leading: attrs["leading"]
                .as_array()
                .map(|comments| {
                    let comments = comments.iter().filter_map(Value::as_str);
                    comments.map(str::to_owned).collect()
                })
                .unwrap_or_default(),
            trailing: text(attrs, "trailing"),
            fallback: attrs["fallback"].as_bool().unwrap_or(false),
            ..Self::default()
        };
        for child in children(value) {
            let attrs = &child["attrs"];
            match child["type"].as_str().unwrap_or_default() {
                "option_text" => option.text = read_leaves(children(child))?,
                "option_effect" => {
                    option.condition = text(attrs, "condition");
                    option.disabled_if = text(attrs, "disabled_if");
                    option.hint = text(attrs, "hint");
                    option.actions = text(attrs, "actions").unwrap_or_default();
                }
                other => return Err(DocError(other.to_owned())),
            }
        }
        Ok(option)
    }
}

/// Words as they are written in a script, as nodes; as the plain text they are
/// where that is no script.
pub(crate) fn text_nodes(text: &str, own: &Shorthands) -> Vec<Value> {
    let read = parse_text_with(text, own).ok();
    let read = read.as_deref().and_then(leaves);
    read.map_or_else(|| plain_nodes(text), |read| leaf_nodes(&read))
}

/// Text without marks, its line breaks as nodes.
fn plain_nodes(text: &str) -> Vec<Value> {
    let mut nodes = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            nodes.push(node("hard_break", json!({}), Vec::new()));
        }
        if !line.is_empty() {
            nodes.push(json!({ "type": "text", "text": line }));
        }
    }
    nodes
}

fn plain_text(nodes: &[Value]) -> String {
    nodes
        .iter()
        .map(|node| match node["type"].as_str() {
            Some("hard_break") => "\n",
            Some("tag") => node["attrs"]["source"].as_str().unwrap_or_default(),
            _ => node["text"].as_str().unwrap_or_default(),
        })
        .collect()
}

fn leaf_nodes(leaves: &[Leaf]) -> Vec<Value> {
    leaves
        .iter()
        .map(|leaf| {
            let mut value = match &leaf.kind {
                LeafKind::Text(text) => json!({ "type": "text", "text": text }),
                LeafKind::Break => json!({ "type": "hard_break" }),
                LeafKind::Tag(source) => json!({ "type": "tag", "attrs": { "source": source } }),
            };
            let marks = leaf.marks.to_json();
            if !marks.is_empty() {
                value["marks"] = Value::Array(marks);
            }
            value
        })
        .collect()
}

impl Marks {
    fn to_json(&self) -> Vec<Value> {
        let factor = |name: &str, factor: Option<f64>| {
            factor.map(|factor| json!({ "type": name, "attrs": { "factor": factor } }))
        };
        let plain = |name: &str, set: bool| set.then(|| json!({ "type": name }));
        let color = self.color.as_ref();
        let font = self.font.as_ref();
        [
            factor("speed", self.speed),
            factor("size", self.size),
            color.map(|color| json!({ "type": "color", "attrs": { "color": color } })),
            font.map(|font| json!({ "type": "font", "attrs": { "font": font } })),
            plain("bold", self.bold),
            plain("italic", self.italic),
            plain("shake", self.shake),
            plain("wave", self.wave),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

/// Reads inline nodes, joining text that the editor keeps in pieces.
fn read_leaves(nodes: &[Value]) -> Result<Vec<Leaf>, DocError> {
    let mut leaves: Vec<Leaf> = Vec::new();
    for node in nodes {
        let kind = match node["type"].as_str().unwrap_or_default() {
            "text" => LeafKind::Text(node["text"].as_str().unwrap_or_default().to_owned()),
            "hard_break" => LeafKind::Break,
            "tag" => LeafKind::Tag(text(&node["attrs"], "source").unwrap_or_default()),
            other => return Err(DocError(other.to_owned())),
        };
        let mut marks = Marks::default();
        for mark in node["marks"].as_array().into_iter().flatten() {
            let attrs = &mark["attrs"];
            match mark["type"].as_str().unwrap_or_default() {
                "speed" => marks.speed = attrs["factor"].as_f64(),
                "size" => marks.size = attrs["factor"].as_f64(),
                "color" => marks.color = text(attrs, "color"),
                "font" => marks.font = text(attrs, "font"),
                "bold" => marks.bold = true,
                "italic" => marks.italic = true,
                "shake" => marks.shake = true,
                "wave" => marks.wave = true,
                other => return Err(DocError(other.to_owned())),
            }
        }
        match (leaves.last_mut(), &kind) {
            (
                Some(Leaf {
                    kind: LeafKind::Text(before),
                    marks: same,
                }),
                LeafKind::Text(more),
            ) if *same == marks => before.push_str(more),
            _ => leaves.push(Leaf { kind, marks }),
        }
    }
    Ok(leaves)
}

#[cfg(test)]
mod tests {
    use kuroko_script::Shorthand;

    use super::*;

    /// The directives of the project: `@enter who=...`.
    fn own() -> Shorthands {
        let enter = Shorthand {
            params: [("who".to_owned(), None)].into(),
            lines: vec!["@show {who}".to_owned()],
            ..Shorthand::default()
        };
        let mut own = Shorthands::default();
        own.insert("enter", enter);
        own
    }

    fn ast_of(source: &str) -> SceneAst {
        parse_scene_with("", source, &own()).ast
    }

    #[test]
    fn the_arguments_of_a_call_stay_as_they_are_written() {
        for (line, card) in [
            ("@call ui:Tuner( night=1+2 ,on=!x ) ->  heard", None),
            ("@call #weather(of=a||b)", None),
            (
                "@call ui:A(n=1+2) -> x <!-- a note -->",
                Some("@call ui:A(n=1+2) -> x"),
            ),
            ("@call ui:A(n=1+2) <!-- (b) -->", Some("@call ui:A(n=1+2)")),
        ] {
            let source = format!("## start\n\n{line}\n");
            let doc = Doc::read(&source, &own()).doc;
            let Block::Card { source, .. } = &doc.blocks[1].kind else {
                panic!("no card: {line}");
            };
            assert_eq!(source, card.unwrap_or(line));
        }
    }

    const SCENE: &str = r#"---
id: demo
title: "A demo"   # keep me
---

<!-- before anything -->

## start | The start

@bg   school "A classroom"   transition=dissolve( 0.8s )
@show rin/normal <!-- she is early -->


<!-- @id demo_001 -->
**Rin** (smile, voice=v1): You {shake}came{/shake}. {w=0.3}I {color=#ff0000}had{/color} hoped so.
A second line.

@if affection >= 3
    Deep narration with {{player.name}}.

    @if other
    Deeper.
    @endif
@elif x
**Rin**: Hm.
@else
@se door
@endif <!-- over -->

@choice <!-- pick -->
<!-- the kind one -->
- Stay [if: a > 1] [disabled_if: b, hint: "No \"way\""] -> @set a += 1; @jump #end
- {wave}Go{/wave} -> <!-- on -->

@wat is this

@choice timeout=5s default=2
- {b}Up{/b} -> @call #end(n=1) -> found
- Down ->

@enter who=rin
@random roll = 1..6

## end

Bye. {do: @se paper; @enter who=rin}{ruby:base|rt}
{font=hand}By {b}hand, {i}and bold{/i}{/b}{/font} at the {term:mill|old mill}.
@call ui:NameInput(default="Yuma") -> player.name
@return local.n + 1
"#;

    fn through_json(doc: &Doc) -> Doc {
        Doc::from_json(&doc.to_json()).expect("our own JSON")
    }

    #[test]
    fn a_document_that_was_not_edited_leaves_the_source_alone() {
        let placed = Doc::read(SCENE, &own());
        let doc = through_json(&placed.doc);
        assert_eq!(doc, placed.doc);
        let merged = doc.merge(SCENE, &own());
        assert_eq!(merged.text, SCENE);
        assert_eq!(merged.spans, placed.spans);
        assert_eq!(placed.doc.blocks.len(), 25);
    }

    #[test]
    fn blocks_know_where_they_are() {
        let placed = Doc::read(SCENE, &own());
        let texts: Vec<_> = placed
            .spans
            .iter()
            .map(|span| span.map(|(start, end)| SCENE[start..end].lines().next().unwrap()))
            .collect();
        assert_eq!(texts[2], Some("## start | The start"));
        assert!(texts[5].unwrap().starts_with("**Rin** (smile"));
        assert_eq!(
            placed.doc.depths(),
            [
                0, 0, 0, 0, 0, 0, 0, 1, 1, 2, 1, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn a_line_that_became_a_card_stands_with_the_cards() {
        let source = "## a\n\nHi.\n\n@se x\n\n/y\n\nYo.\n";
        let mut doc = Doc::read(source, &own()).doc;
        doc.blocks[3].kind = Block::Card {
            source: "@se y".to_owned(),
            trailing: None,
        };
        doc.blocks[3].gap = false;
        assert_eq!(
            doc.merge(source, &own()).text,
            source.replace("\n\n/y", "\n@se y")
        );
        // Cards that stood apart stay apart.
        let source = source.replace("/y", "@se y");
        let mut doc = Doc::read(&source, &own()).doc;
        doc.blocks[3].kind = Block::Card {
            source: "@se z".to_owned(),
            trailing: None,
        };
        assert_eq!(
            doc.merge(&source, &own()).text,
            source.replace("@se y", "@se z")
        );
    }

    #[test]
    fn only_the_edited_block_is_written_anew() {
        let mut doc = Doc::read(SCENE, &own()).doc;
        let Block::Dialogue { speaker, text } = &mut doc.blocks[5].kind else {
            panic!("the line");
        };
        speaker.expression = Some("sad".to_owned());
        text.insert(
            0,
            Leaf {
                kind: LeafKind::Text("@Oh {no}. ".to_owned()),
                marks: Marks::default(),
            },
        );
        let merged = doc.merge(SCENE, &own());
        let old = "**Rin** (smile, voice=v1): You ";
        let new = "**Rin** (sad, voice=v1): @Oh \\{no}. You ";
        assert_eq!(merged.text, SCENE.replace(old, new));
        assert_eq!(Doc::read(&merged.text, &own()).doc, through_json(&doc));
    }

    #[test]
    fn blocks_come_and_go() {
        let mut doc = Doc::read(SCENE, &own()).doc;
        let line = |text: &str| DocBlock {
            id: None,
            gap: false,
            kind: Block::Narration(vec![Leaf {
                kind: LeafKind::Text(text.to_owned()),
                marks: Marks::default(),
            }]),
        };
        doc.blocks.insert(5, line("# New"));
        doc.blocks.insert(6, line(""));
        let merged = doc.merge(SCENE, &own());
        let place = "@show rin/normal <!-- she is early -->\n";
        let source = SCENE.replace(
            &format!("{place}\n\n<!-- @id"),
            &format!("{place}\\# New\n\n<!-- @id"),
        );
        assert_eq!(merged.text, source);
        assert_eq!(merged.spans[6], None);
        assert_eq!(merged.spans.len(), doc.blocks.len());

        doc.blocks.remove(6);
        doc.blocks.remove(5);
        assert_eq!(
            doc.merge(&merged.text, &own())
                .text
                .replace("\n\n\n", "\n\n"),
            { SCENE.replace("\n\n\n", "\n\n") }
        );
    }

    #[test]
    fn every_scene_written_anew_means_the_same() {
        let doc = Doc::read(SCENE, &own()).doc;
        let merged = doc.merge("", &own());
        assert_eq!(Doc::read(&merged.text, &own()).doc, doc, "{}", merged.text);
        let known = ast_of(SCENE);
        assert_eq!(ast_of(&merged.text), known);
    }

    #[test]
    fn what_marks_cannot_say_stays_source() {
        let source = "## start\n\n{speed=2}a{speed=2}b{/speed}{/speed}\n\n**Rin**:\n\nx\n";
        let placed = Doc::read(source, &own());
        assert!(matches!(&placed.doc.blocks[1].kind, Block::Raw(_)));
        assert!(matches!(&placed.doc.blocks[2].kind, Block::Raw(text) if text == "**Rin**:"));
        assert_eq!(placed.doc.merge(source, &own()).text, source);
        assert_eq!(placed.doc.merge("", &own()).text, source);
    }

    #[test]
    fn a_comment_between_an_id_and_its_beat_is_put_in_order() {
        let source = "## start\n\n<!-- @id a -->\n<!-- note -->\nOne.\n\nTwo.\n";
        let placed = Doc::read(source, &own());
        assert_eq!(placed.doc.blocks.len(), 4);
        let merged = placed.doc.merge(source, &own());
        assert_eq!(ast_of(&merged.text), ast_of(source));
        assert_eq!(Doc::read(&merged.text, &own()).doc, placed.doc);
    }

    #[test]
    fn the_option_that_is_taken_stays_the_same_one() {
        let source = "## a\n\n@choice timeout=5s default=2\n- One ->\n- Two ->\n- Three ->\n";
        let mut doc = Doc::read(source, &own()).doc;
        let Block::Choice { options, .. } = &mut doc.blocks[1].kind else {
            panic!("the menu");
        };
        options.swap(0, 1);
        let first = "## a\n\n@choice timeout=5s default=1\n- Two ->\n- One ->\n- Three ->\n";
        assert_eq!(doc.merge(source, &own()).text, first);
        let Block::Choice { options, .. } = &mut doc.blocks[1].kind else {
            panic!("the menu");
        };
        // Without it there is still one that can be taken.
        options.remove(0);
        let text = doc.merge(source, &own()).text;
        assert_eq!(
            text,
            "## a\n\n@choice timeout=5s default=1\n- One ->\n- Three ->\n"
        );
    }

    #[test]
    fn a_directive_of_the_project_is_a_card() {
        let source = "## a\n\n@enter who=rin\n";
        let doc = Doc::read(source, &own()).doc;
        assert!(
            matches!(&doc.blocks[1].kind, Block::Card { source, .. } if source == "@enter who=rin")
        );
        // One that nobody knows is source.
        let doc = Doc::read(source, &Shorthands::default()).doc;
        assert!(matches!(&doc.blocks[1].kind, Block::Raw(_)));
    }

    #[test]
    fn an_open_if_stays_source() {
        let source = "## start\n\n@if a\nOne.\n";
        let placed = Doc::read(source, &own());
        assert!(matches!(&placed.doc.blocks[1].kind, Block::Raw(text) if text == "@if a\nOne."));
        assert_eq!(placed.doc.merge(source, &own()).text, source);
    }
}
