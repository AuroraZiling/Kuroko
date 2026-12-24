//! The line-oriented, error-recovering parser of `.scene.md` files.

use serde::Deserialize;

use crate::{
    ast::{
        BeatId, Block, BlockKind, Choice, ChoiceOption, Dialogue, DialogueMode, DisabledIf,
        Frontmatter, IfBlock, IfBranch, Label, SceneAst,
    },
    diagnostic::{Code, Diagnostic, Problem},
    directive::{expression, parse_actions, parse_directive, parse_limit, split_name},
    inline::{InlineParser, parse_inline},
    name::fill_name,
    scan::{Cursor, is_id, is_key},
    shorthand::Shorthands,
    span::{LineIndex, Span, Trivia},
};

/// The label content before any heading belongs to.
pub const IMPLICIT_LABEL: &str = "start";
/// How deep `@if` blocks may nest.
const MAX_IF_DEPTH: usize = 24;

/// What [`parse_scene`] returns: always a tree, and what is wrong with the source.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedScene {
    /// The tree. Source that could not be read is kept as [`BlockKind::Invalid`].
    pub ast: SceneAst,
    /// `KRK-E001` diagnostics, in source order.
    pub diagnostics: Vec<Diagnostic>,
}

/// Parses the scene `source`; `file` names it in diagnostics.
pub fn parse_scene(file: &str, source: &str) -> ParsedScene {
    parse_scene_with(file, source, &Shorthands::default())
}

/// Like [`parse_scene`], in a project with directives of its own.
pub fn parse_scene_with(file: &str, source: &str, shorthands: &Shorthands) -> ParsedScene {
    let mut parser = Parser {
        source,
        shorthands,
        lines: lines(source),
        next: 0,
        problems: Vec::new(),
        depth: 0,
    };
    let ast = parser.scene();
    let index = LineIndex::new(source);
    parser.problems.sort_by_key(|problem| problem.span.start);
    let diagnostics = parser
        .problems
        .into_iter()
        .map(
            |Problem {
                 span,
                 message,
                 help,
             }| {
                let mut diagnostic =
                    Diagnostic::new(Code::Syntax, file, source, &index, span, message);
                diagnostic.help = help;
                diagnostic
            },
        )
        .collect();
    ParsedScene { ast, diagnostics }
}

/// A line without its terminator and surrounding blanks.
#[derive(Debug, Clone, Copy)]
struct Line<'a> {
    text: &'a str,
    /// File offset of `text`.
    start: usize,
}

impl Line<'_> {
    fn span(&self) -> Span {
        Span::new(self.start, self.start + self.text.len())
    }

    /// Whether the line cannot continue a paragraph.
    fn ends_paragraph(&self) -> bool {
        self.text.is_empty()
            || ["@", "#", "**", "<!--"]
                .iter()
                .any(|s| self.text.starts_with(s))
    }
}

fn lines(source: &str) -> Vec<Line<'_>> {
    const BLANKS: [char; 3] = [' ', '\t', '\r'];
    let mut start = if source.starts_with('\u{feff}') {
        '\u{feff}'.len_utf8()
    } else {
        0
    };
    source[start..]
        .split('\n')
        .map(|raw| {
            let text = raw.trim_start_matches(BLANKS);
            let line = Line {
                start: start + raw.len() - text.len(),
                text: text.trim_end_matches(BLANKS),
            };
            start += raw.len() + 1;
            line
        })
        .collect()
}

struct Parser<'a> {
    source: &'a str,
    shorthands: &'a Shorthands,
    lines: Vec<Line<'a>>,
    next: usize,
    problems: Vec<Problem>,
    depth: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<Line<'a>> {
        self.lines.get(self.next).copied()
    }

    fn scene(&mut self) -> SceneAst {
        let mut ast = SceneAst {
            frontmatter: self.frontmatter(),
            ..SceneAst::default()
        };
        let body = self.body(false);
        if body
            .iter()
            .all(|block| matches!(block.kind, BlockKind::Comment(_)))
        {
            ast.preamble = body;
        } else {
            let start = body[0].span.start;
            ast.labels.push(Label {
                id: IMPLICIT_LABEL.to_owned(),
                title: None,
                implicit: true,
                body,
                span: Trivia(Span::new(start, start)),
            });
        }
        while let Some(line) = self.peek() {
            // `body` stops only at a `##` heading or the end.
            self.next += 1;
            let (id, title) = self.heading(line);
            if ast.labels.iter().any(|label| label.id == id) {
                self.problems
                    .push(Problem::new(line.span(), format!("duplicate label `{id}`")));
            }
            let body = self.body(false);
            ast.labels.push(Label {
                id,
                title,
                implicit: false,
                body,
                span: Trivia(line.span()),
            });
        }
        ast
    }

    fn frontmatter(&mut self) -> Option<Frontmatter> {
        // Blank lines before the fence are harmless.
        let first = self.lines.iter().position(|line| !line.text.is_empty())?;
        let open = self.lines[first];
        if open.text != "---" {
            return None;
        }
        let Some(length) = self.lines[first + 1..]
            .iter()
            .position(|line| line.text == "---")
        else {
            self.next = first + 1;
            self.problems.push(Problem::new(
                open.span(),
                "the frontmatter is never closed by `---`",
            ));
            return None;
        };
        let close = self.lines[first + 1 + length];
        self.next = first + length + 2;
        let raw_start = self.source[open.start..]
            .find('\n')
            .map_or(self.source.len(), |newline| open.start + newline + 1);
        let raw_end = self.source[..close.start]
            .rfind('\n')
            .map_or(raw_start, |newline| newline + 1);
        let raw = &self.source[raw_start..raw_end.max(raw_start)];

        #[derive(Deserialize, Default)]
        struct Header {
            id: Option<String>,
            title: Option<String>,
            chapter: Option<String>,
            default_mode: Option<DialogueMode>,
        }
        let header = if raw.trim().is_empty() {
            Header::default()
        } else {
            serde_saphyr::from_str(raw).unwrap_or_else(|error: serde_saphyr::Error| {
                let offset = error.location().map_or(0, |at| {
                    LineIndex::new(raw).offset(raw, at.line() as u32, at.column() as u32)
                });
                let end = raw[offset..]
                    .find('\n')
                    .map_or(raw.len(), |newline| offset + newline);
                let span = Span::new(raw_start + offset, raw_start + end);
                let message = error.without_snippet().to_string();
                self.problems.push(Problem::new(
                    span,
                    format!("invalid frontmatter: {message}"),
                ));
                Header::default()
            })
        };
        if let Some(id) = &header.id
            && !(!id.is_empty() && id.chars().all(is_id))
        {
            self.problems.push(Problem::new(
                open.span(),
                format!("`{id}` is not a valid scene id"),
            ));
        }
        Some(Frontmatter {
            raw: raw.replace("\r\n", "\n").trim_end().to_owned(),
            id: header.id,
            title: header.title,
            chapter: header.chapter,
            default_mode: header.default_mode,
            span: Trivia(open.span().to(close.span())),
        })
    }

    /// Reads `## id | Title`.
    fn heading(&mut self, line: Line<'a>) -> (String, Option<String>) {
        let text = line.text.trim_start_matches('#').trim();
        let (id, title) = match text.split_once('|') {
            Some((id, title)) => (id.trim(), Some(title.trim())),
            None => (text, None),
        };
        if id.is_empty() || !id.chars().all(is_id) {
            let problem = Problem::new(line.span(), format!("`{id}` is not a valid label id"));
            self.problems.push(if id.contains(' ') && title.is_none() {
                problem.help(format!("write an id, then the title: `## some_id | {id}`"))
            } else {
                problem.help("ids use letters, digits, `_`, `-` and `.`")
            });
        }
        (
            id.to_owned(),
            title.filter(|title| !title.is_empty()).map(str::to_owned),
        )
    }

    /// Reads blocks up to a `##` heading, the end of the file or, inside an
    /// `@if`, the directive ending the branch.
    fn body(&mut self, in_branch: bool) -> Vec<Block> {
        let mut blocks: Vec<Block> = Vec::new();
        let mut pending: Option<BeatId> = None;
        let mut blank = false;
        while let Some(line) = self.peek() {
            if line.text.is_empty() {
                blank = true;
                self.next += 1;
                continue;
            }
            if is_heading(line.text) {
                break;
            }
            if in_branch
                && matches!(split_name(line.text, 0).0, "elif" | "else" | "endif")
                && line.text.starts_with('@')
            {
                break;
            }
            let first = self.next;
            let (kind, trailing_comment) = match self.block(line) {
                Parsed::Id(id) => {
                    if let Some(id) = pending.replace(id) {
                        self.dangling(id, &mut blocks, blank);
                    }
                    continue;
                }
                Parsed::Block(kind, trailing_comment) => (kind, trailing_comment),
            };
            let last = self.lines[first..self.next]
                .iter()
                .rfind(|line| !line.text.is_empty())
                .map_or(line.span().end, |line| line.span().end);
            let mut block = Block {
                kind,
                id: None,
                trailing_comment,
                blank_before: Trivia(blank),
                span: Trivia(Span::new(line.start, last)),
            };
            if !matches!(block.kind, BlockKind::Comment(_)) {
                // A beat that did not parse keeps its id with its source.
                if block.is_beat() || matches!(block.kind, BlockKind::Invalid(_)) {
                    block.id = pending.take();
                } else if let Some(id) = pending.take() {
                    self.dangling(id, &mut blocks, blank);
                }
            }
            blocks.push(block);
            blank = false;
        }
        if let Some(id) = pending {
            self.dangling(id, &mut blocks, blank);
        }
        blocks
    }

    /// Reports a frozen id that precedes no beat, keeping it as a comment.
    fn dangling(&mut self, id: BeatId, blocks: &mut Vec<Block>, blank: bool) {
        self.problems.push(
            Problem::new(
                *id.span,
                format!("the frozen id `{}` precedes no beat", id.id),
            )
            .help("place it right before dialogue, narration, `@choice`, `@call` or `@wait`"),
        );
        blocks.push(Block {
            kind: BlockKind::Comment(format!("@id {}", id.id)),
            id: None,
            trailing_comment: None,
            blank_before: Trivia(blank),
            span: id.span,
        });
    }

    /// Reads the block starting at `line`, moving past it.
    fn block(&mut self, line: Line<'a>) -> Parsed {
        if line.text.starts_with("<!--")
            && let Some(parsed) = self.comment(line)
        {
            return parsed;
        }
        if line.text.starts_with('@') {
            return self.directive(line);
        }
        if line.text.starts_with("**") {
            return self.dialogue(line);
        }
        if line.text.starts_with('#') {
            self.next += 1;
            let problem = Problem::new(line.span(), "only `## label` headings are allowed");
            self.problems
                .push(problem.help("a scene's title goes in the frontmatter's `title`"));
            return invalid(line.text);
        }
        if line.text.len() >= 3 && line.text.bytes().all(|b| b == b'-') {
            self.next += 1;
            let problem = Problem::new(line.span(), "`---` only fences the frontmatter");
            self.problems
                .push(problem.help("separate parts of a scene with `## label` headings"));
            return invalid(line.text);
        }
        let first = self.next;
        let mut text = InlineParser::new(self.shorthands);
        self.paragraph(&mut text);
        match text.finish() {
            Ok(text) => Parsed::Block(BlockKind::Narration(text), None),
            Err(problems) => self.invalid_lines(first, problems),
        }
    }

    /// Reads the lines of a paragraph into `text`.
    fn paragraph(&mut self, text: &mut InlineParser<'_>) {
        let first = self.next;
        while let Some(line) = self.peek() {
            // A paragraph's first line may start with an inline comment.
            if line.ends_paragraph() && !(self.next == first && line.text.starts_with("<!--")) {
                break;
            }
            text.line(line.text, line.start);
            self.next += 1;
        }
    }

    fn invalid_lines(&mut self, first: usize, problems: Vec<Problem>) -> Parsed {
        self.problems.extend(problems);
        let raw: Vec<&str> = self.lines[first..self.next]
            .iter()
            .map(|line| line.text)
            .collect();
        invalid(raw.join("\n").trim_end())
    }

    /// Reads a comment on lines of its own; `None` when text follows it, which
    /// makes it part of a paragraph.
    fn comment(&mut self, line: Line<'a>) -> Option<Parsed> {
        let rest = &self.source[line.start..];
        let Some(end) = rest.find("-->") else {
            self.next = self.lines.len();
            self.problems.push(Problem::new(
                line.span(),
                "the comment is never closed by `-->`",
            ));
            return Some(invalid(rest.trim_end()));
        };
        let after = line.start + end + 3;
        if !self.source[after..]
            .split('\n')
            .next()
            .unwrap_or_default()
            .trim()
            .is_empty()
        {
            if !rest[..end].contains('\n') {
                return None;
            }
            let span = Span::new(after, after);
            self.problems.push(Problem::new(
                span,
                "text cannot follow a comment of several lines",
            ));
        }
        while self.peek().is_some_and(|line| line.start < after) {
            self.next += 1;
        }
        let content = commented(&rest[..end + 3]).replace("\r\n", "\n");
        let Some(id) = content
            .strip_prefix("@id")
            .filter(|id| !id.starts_with(is_id))
        else {
            return Some(Parsed::Block(BlockKind::Comment(content), None));
        };
        let id = id.trim();
        let span = Span::new(line.start, after);
        if id.is_empty() || !id.chars().all(is_id) {
            self.problems.push(Problem::new(
                span,
                "a frozen id is written `<!-- @id ch01_001 -->`",
            ));
            return Some(Parsed::Block(BlockKind::Comment(content), None));
        }
        Some(Parsed::Id(BeatId {
            id: id.to_owned(),
            span: Trivia(span),
        }))
    }

    fn directive(&mut self, line: Line<'a>) -> Parsed {
        self.next += 1;
        let (text, comment) = split_trailing_comment(line.text);
        let (name, _, rest, rest_base) = split_name(text, line.start);
        let result = match name {
            "if" => return self.if_block(line, rest, rest_base, comment),
            "elif" | "else" | "endif" => Err(Problem::new(
                line.span(),
                format!("`@{name}` without an `@if`"),
            )),
            "choice" => return self.choice(line, rest, rest_base, comment),
            _ => parse_directive(text, line.start, self.shorthands),
        };
        match result {
            Ok(directive) => Parsed::Block(BlockKind::Directive(directive), comment),
            Err(problem) => {
                self.problems.push(problem);
                invalid(line.text)
            }
        }
    }

    fn if_block(
        &mut self,
        line: Line<'a>,
        condition: &str,
        base: usize,
        comment: Option<String>,
    ) -> Parsed {
        if self.depth == MAX_IF_DEPTH {
            self.problems
                .push(Problem::new(line.span(), "`@if` blocks nest too deep"));
            return invalid(line.text);
        }
        self.depth += 1;
        let first = self.next - 1;
        let problems_before = self.problems.len();
        let mut valid = true;
        let mut branches = Vec::new();
        let mut end_comment = None;
        // The condition of the branch being read; `None` for `@else`.
        let mut head = Some(expression(condition, base));
        let mut span = line.span();
        let mut trailing_comment = comment;
        loop {
            let is_else = head.is_none();
            let condition = match head.take() {
                Some(Ok(condition)) => Some(condition),
                Some(Err(problem)) => {
                    valid = false;
                    self.problems.push(problem);
                    None
                }
                None => None,
            };
            let body = self.body(true);
            branches.push(IfBranch {
                condition,
                body,
                trailing_comment: trailing_comment.take(),
                span: Trivia(span),
            });
            let Some(next) = self.peek().filter(|next| next.text.starts_with('@')) else {
                valid = false;
                let problem = Problem::new(line.span(), "`@if` is never closed");
                self.problems
                    .push(problem.help("end it with `@endif` before the next `##` label"));
                break;
            };
            self.next += 1;
            let (text, comment) = split_trailing_comment(next.text);
            let (name, _, rest, rest_base) = split_name(text, next.start);
            if name != "elif" && !rest.trim().is_empty() {
                valid = false;
                self.problems.push(Problem::new(
                    next.span(),
                    format!("`@{name}` takes nothing"),
                ));
            }
            if name == "endif" {
                end_comment = comment;
                break;
            }
            if is_else {
                valid = false;
                let message = format!("`@{name}` after `@else`");
                self.problems.push(Problem::new(next.span(), message));
            }
            head = (name == "elif").then(|| expression(rest, rest_base));
            span = next.span();
            trailing_comment = comment;
        }
        self.depth -= 1;
        if valid {
            return Parsed::Block(
                BlockKind::If(IfBlock {
                    branches,
                    end_comment,
                }),
                None,
            );
        }
        // Keep the source as it is; what the branches reported stands.
        debug_assert!(self.problems.len() > problems_before);
        self.invalid_lines(first, Vec::new())
    }

    fn choice(
        &mut self,
        line: Line<'a>,
        rest: &str,
        rest_base: usize,
        comment: Option<String>,
    ) -> Parsed {
        let first = self.next - 1;
        let mut problems = Vec::new();
        let rest_span = Span::new(rest_base, rest_base + rest.trim_end().len());
        let limit = parse_limit(rest_span, rest, rest_base).unwrap_or_else(|problem| {
            const OWN: &str = "write each option on its own line: `- Label -> @jump #label`";
            problems.push(match problem.help {
                Some(_) => problem,
                None => problem.help(OWN),
            });
            None
        });
        let mut options = Vec::new();
        loop {
            let resume = self.next;
            let mut leading_comments = Vec::new();
            // Blank lines and comments belong to the menu only when another option follows.
            while let Some(line) = self.peek() {
                if line.text.is_empty() {
                    self.next += 1;
                } else if line.text.starts_with("<!--") && line.text.ends_with("-->") {
                    leading_comments.push(commented(line.text).to_owned());
                    self.next += 1;
                } else {
                    break;
                }
            }
            let Some(option) = self.peek().filter(|line| is_option(line.text)) else {
                self.next = resume;
                break;
            };
            self.next += 1;
            match parse_option(option, leading_comments, self.shorthands) {
                Ok(option) => options.push(option),
                Err(found) => problems.extend(found),
            }
        }
        if options.is_empty() && problems.is_empty() {
            let problem = Problem::new(line.span(), "`@choice` has no options");
            problems.push(problem.help("write each option as `- Label -> @jump #label`"));
        }
        if let Some(limit) = limit.filter(|limit| limit.default >= options.len())
            && problems.is_empty()
        {
            let message = format!("there is no option {}", limit.default + 1);
            problems.push(Problem::new(rest_span, message));
        }
        if problems.is_empty() {
            Parsed::Block(BlockKind::Choice(Choice { options, limit }), comment)
        } else {
            self.invalid_lines(first, problems)
        }
    }

    fn dialogue(&mut self, line: Line<'a>) -> Parsed {
        let first = self.next;
        self.next += 1;
        let mut cursor = Cursor::new(line.text, line.start);
        let header = match dialogue_header(&mut cursor) {
            Ok(header) => header,
            Err(problem) => return self.invalid_lines(first, vec![problem]),
        };
        let mut text = InlineParser::new(self.shorthands);
        cursor.skip_spaces();
        if !cursor.at_end() {
            text.line(cursor.rest(), cursor.offset());
        }
        while let Some(line) = self.peek().filter(|line| !line.ends_paragraph()) {
            text.line(line.text, line.start);
            self.next += 1;
        }
        if text.is_empty() {
            return self.invalid_lines(
                first,
                vec![Problem::new(line.span(), "the dialogue has no text")],
            );
        }
        match text.finish() {
            Ok(text) => Parsed::Block(BlockKind::Dialogue(Dialogue { text, ..header }), None),
            Err(problems) => self.invalid_lines(first, problems),
        }
    }
}

// It is large enough for the lint only where pointers have 64 bits.
#[allow(clippy::large_enum_variant, reason = "it is taken apart at once")]
enum Parsed {
    Block(BlockKind, Option<String>),
    Id(BeatId),
}

fn invalid(raw: &str) -> Parsed {
    Parsed::Block(BlockKind::Invalid(raw.to_owned()), None)
}

fn is_heading(text: &str) -> bool {
    text.strip_prefix("##")
        .is_some_and(|rest| !rest.starts_with('#'))
}

fn is_option(text: &str) -> bool {
    text.strip_prefix('-')
        .is_some_and(|rest| rest.starts_with([' ', '\t']))
}

/// What a comment says, given with its marks. As in Markdown, the marks of an
/// empty one may overlap: `<!-->` and `<!--->` are comments too.
pub(crate) fn commented(comment: &str) -> &str {
    let end = comment.len() - "-->".len();
    comment.get("<!--".len()..end).unwrap_or_default().trim()
}

/// Takes a comment off the end of a directive's or an option's line.
fn split_trailing_comment(text: &str) -> (&str, Option<String>) {
    if !text.ends_with("-->") {
        return (text, None);
    }
    let (mut quoted, mut escaped) = (false, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => quoted = !quoted,
            '<' if !quoted && text[i..].starts_with("<!--") => {
                let comment = commented(&text[i..]);
                return (text[..i].trim_end(), Some(comment.to_owned()));
            }
            _ => {}
        }
    }
    (text, None)
}

/// Reads `**Speaker** as "Name" (expr, voice=key):`.
fn dialogue_header(cursor: &mut Cursor<'_>) -> Result<Dialogue, Problem> {
    const FORM: &str = "dialogue is written `**Speaker** (expression, voice=key): text`";
    let start = cursor.offset();
    cursor.eat("**");
    let name_start = cursor.offset();
    let Some(length) = cursor.rest().find("**") else {
        cursor.advance(cursor.rest().len());
        return Err(Problem::new(
            cursor.span_from(start),
            "the speaker's `**` is never closed",
        )
        .help(FORM));
    };
    let raw = &cursor.rest()[..length];
    cursor.advance(length);
    let speaker_span = cursor.span_from(name_start);
    cursor.eat("**");
    let speaker = raw.trim();
    if speaker.is_empty() {
        return Err(Problem::new(speaker_span, "the speaker has no name").help(FORM));
    }
    if speaker.ends_with([':', '：']) {
        return Err(Problem::new(speaker_span, "the `:` goes after the closing `**`").help(FORM));
    }
    cursor.skip_spaces();
    let mut display_as = None;
    if let Some(rest) = cursor.rest().strip_prefix("as")
        && rest.trim_start().starts_with('"')
    {
        cursor.eat("as");
        cursor.skip_spaces();
        display_as = Some(
            cursor
                .string()
                .map_err(|(span, message)| Problem::new(span, message))?,
        );
        cursor.skip_spaces();
    }
    let (mut expression, mut voice) = (None, None);
    if cursor.peek() == Some('(') {
        let open = cursor.offset();
        let Some(close) = cursor.rest().find(')') else {
            return Err(Problem::new(cursor.here(), "missing `)`").help(FORM));
        };
        let inside = &cursor.rest()[1..close];
        cursor.advance(close + 1);
        let span = cursor.span_from(open);
        for part in inside.split(',').map(str::trim) {
            let voice_key = part.strip_prefix("voice").map(str::trim_start);
            let slot = match voice_key
                .and_then(|rest| rest.strip_prefix('='))
                .map(str::trim)
            {
                Some(key) if !key.is_empty() && key.chars().all(is_key) => {
                    voice.replace(key.to_owned())
                }
                None if !part.is_empty()
                    && fill_name(part, |_| "x".to_owned()).chars().all(is_id) =>
                {
                    expression.replace(part.to_owned())
                }
                _ => {
                    let message = format!("`{part}` is neither an expression nor `voice=<key>`");
                    return Err(Problem::new(span, message).help(FORM));
                }
            };
            if slot.is_some() {
                let message = "only one expression and one voice are allowed";
                return Err(Problem::new(span, message).help(FORM));
            }
        }
        cursor.skip_spaces();
    }
    if !cursor.eat(":") {
        let here = cursor.here();
        return Err(match cursor.peek() {
            Some('：') => Problem::new(here, "write an ASCII `:` after the speaker"),
            _ => Problem::new(here, "expected `:` after the speaker").help(format!(
                "{FORM}; to start narration with `**`, escape it as `\\**`"
            )),
        });
    }
    Ok(Dialogue {
        speaker: speaker.to_owned(),
        speaker_span: Trivia(speaker_span),
        display_as,
        expression,
        voice,
        text: Vec::new(),
    })
}

/// Reads `- Label [if: ...] [disabled_if: ..., hint: "..."] -> actions`.
fn parse_option(
    line: Line<'_>,
    leading_comments: Vec<String>,
    shorthands: &Shorthands,
) -> Result<ChoiceOption, Vec<Problem>> {
    let mut cursor = Cursor::new(line.text, line.start);
    cursor.eat("-");
    cursor.skip_spaces();
    let label_start = cursor.offset();

    // The label ends at the first condition or arrow outside escapes, tags and
    // comments.
    let rest = cursor.rest();
    let mut end = None;
    let (mut skip, mut depth, mut comment_end) = (false, 0_i32, 0);
    for (i, c) in rest.char_indices() {
        match c {
            _ if i < comment_end => {}
            _ if skip => skip = false,
            '\\' => skip = true,
            '{' => depth += 1,
            '}' => depth -= 1,
            _ if depth > 0 => {}
            '<' if rest[i..].starts_with("<!--") => {
                comment_end = rest[i..].find("-->").map_or(rest.len(), |end| i + end + 3);
            }
            '[' if ["[if:", "[disabled_if:"]
                .iter()
                .any(|s| rest[i..].starts_with(s)) =>
            {
                end = Some(i);
                break;
            }
            '-' if rest[i..].starts_with("->") => {
                end = Some(i);
                break;
            }
            _ => {}
        }
    }
    let Some(end) = end else {
        return Err(vec![
            Problem::new(line.span(), "the option has no `->`")
                .help("say what choosing it does: `- Label -> @jump #label`"),
        ]);
    };
    let label = rest[..end].trim_end();
    if label.is_empty() {
        return Err(vec![Problem::new(line.span(), "the option has no label")]);
    }
    let label = parse_inline(label, label_start, shorthands)?;
    if let Some(cue) = label.iter().find(|inline| {
        use crate::ast::InlineKind::{Do, NoWait, Pause, Speed};
        matches!(inline.kind, Do(_) | NoWait | Pause(_) | Speed(..))
    }) {
        let problem = Problem::new(*cue.span, "option labels take no pacing or staging tags");
        return Err(vec![problem]);
    }
    // From here on a quotation mark opens a string; in the label it is text.
    let (rest, trailing_comment) = split_trailing_comment(&rest[end..]);
    let mut cursor = Cursor::new(rest, label_start + end);

    let mut option = ChoiceOption {
        leading_comments,
        label,
        condition: None,
        disabled_if: None,
        actions: Vec::new(),
        trailing_comment,
        span: Trivia(line.span()),
    };
    while cursor.peek() == Some('[') {
        let start = cursor.offset();
        let Some(close) = closing_bracket(cursor.rest()) else {
            return Err(vec![Problem::new(line.span(), "missing `]`")]);
        };
        let content = &cursor.rest()[1..close];
        cursor.advance(close + 1);
        let span = cursor.span_from(start);
        let problem = |message: &str| Err(vec![Problem::new(span, message)]);
        if let Some(condition) = content.strip_prefix("if:") {
            if option.condition.is_some() {
                return problem("only one `[if: ...]` is allowed");
            }
            let condition = expression(condition, start + 4).map_err(|problem| vec![problem])?;
            option.condition = Some(condition);
        } else if let Some(rest) = content.strip_prefix("disabled_if:") {
            if option.disabled_if.is_some() {
                return problem("only one `[disabled_if: ...]` is allowed");
            }
            let (condition, hint) = match find_hint(rest) {
                None => (rest, None),
                Some((comma, hint_at)) => {
                    let mut hint = Cursor::new(&rest[hint_at..], start + 13 + hint_at);
                    hint.skip_spaces();
                    let text = (hint.peek() == Some('"'))
                        .then(|| hint.string().ok())
                        .flatten()
                        .filter(|_| hint.rest().trim().is_empty());
                    let Some(text) = text else {
                        return problem("a hint is a quoted string: `hint: \"...\"`");
                    };
                    (&rest[..comma], Some(text))
                }
            };
            let condition = expression(condition, start + 13).map_err(|problem| vec![problem])?;
            option.disabled_if = Some(DisabledIf { condition, hint });
        } else {
            return problem("expected `[if: ...]` or `[disabled_if: ...]`");
        }
        cursor.skip_spaces();
    }
    if !cursor.eat("->") {
        let here = cursor.here();
        return Err(vec![Problem::new(
            here,
            "expected `->` after the option's conditions",
        )]);
    }
    option.actions = parse_actions(cursor.rest(), cursor.offset(), shorthands)
        .map_err(|problem| vec![problem])?;
    use crate::ast::Directive::{Call, CallLabel, Jump, Local, Random, Return, Set};
    for (i, action) in option.actions.iter().enumerate() {
        let name = action.directive.name();
        let parts = action.directive.parts();
        if !parts.iter().all(|part| {
            matches!(
                part,
                Set { .. }
                    | Local { .. }
                    | Random { .. }
                    | Jump(_)
                    | Call(_)
                    | CallLabel(_)
                    | Return { .. }
            )
        }) {
            let message = format!("`@{name}` cannot be an option's action");
            return Err(vec![Problem::new(*action.span, message).help(
                "options take `@set`, `@local`, `@random`, `@jump`, `@call` and `@return`; \
                 stage in the target label",
            )]);
        }
        let leaves = parts
            .iter()
            .any(|part| matches!(part, Jump(_) | Return { .. }));
        if leaves && i + 1 != option.actions.len() {
            let message = format!("nothing runs after an option's `@{name}`");
            return Err(vec![Problem::new(*action.span, message)]);
        }
    }
    Ok(option)
}

/// The offset of the `]` closing the `[` that `text` starts with.
fn closing_bracket(text: &str) -> Option<usize> {
    let (mut depth, mut quoted, mut escaped) = (0, false, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            _ if quoted => {}
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Finds `, hint:` outside strings: the comma's offset and that of what follows the colon.
fn find_hint(text: &str) -> Option<(usize, usize)> {
    let (mut quoted, mut escaped) = (false, false);
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            ',' if !quoted => {
                let rest = &text[i + 1..];
                let trimmed = rest.trim_start();
                if let Some(value) = trimmed.strip_prefix("hint:") {
                    return Some((i, text.len() - value.len()));
                }
            }
            _ => {}
        }
    }
    None
}
