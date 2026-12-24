//! Parsing the text of dialogue, narration and choice labels.

use crate::{
    ast::{Inline, InlineKind},
    diagnostic::Problem,
    directive::{parse_actions, parse_duration, signed_decimal},
    parser::commented,
    scan::{Cursor, is_id, is_ident, is_var_path},
    shorthand::Shorthands,
    span::{Span, Trivia},
};

/// How deep `{shake}`-like spans may nest.
const MAX_DEPTH: usize = 16;
/// Characters a backslash makes literal.
const ESCAPABLE: &str = "\\{}*@#<-[";
const TAGS: &str = "`{w}`, `{nw}`, `{speed=0.5}`, `{shake}`, `{wave}`, `{color=#hex}`, \
                    `{size=1.2}`, `{b}`, `{i}`, `{font=name}`, `{ruby:base|rt}`, \
                    `{term:key|words}`, `{do: @se key}` and `{{variable}}`";

/// A `{tag}` waiting for its `{/tag}`.
struct Open {
    name: &'static str,
    /// The factor of `speed` and `size`.
    factor: f64,
    /// The value of `color` and `font`.
    value: String,
    span: Span,
    children: Vec<Inline>,
}

/// Collects the inline content of a paragraph line by line.
pub(crate) struct InlineParser<'s> {
    shorthands: &'s Shorthands,
    done: Vec<Inline>,
    open: Vec<Open>,
    problems: Vec<Problem>,
}

/// Parses a single line of inline content.
pub(crate) fn parse_inline(
    text: &str,
    base: usize,
    shorthands: &Shorthands,
) -> Result<Vec<Inline>, Vec<Problem>> {
    let mut parser = InlineParser::new(shorthands);
    parser.line(text, base);
    parser.finish()
}

/// Parses what is said outside of a script, such as a translation of a line:
/// the text of a paragraph with its tags, or everything wrong with it.
pub fn parse_text(text: &str) -> Result<Vec<Inline>, Vec<Problem>> {
    parse_text_with(text, &Shorthands::default())
}

/// Like [`parse_text`], in a project with directives of its own.
pub fn parse_text_with(text: &str, shorthands: &Shorthands) -> Result<Vec<Inline>, Vec<Problem>> {
    let mut parser = InlineParser::new(shorthands);
    let mut base = 0;
    for line in text.split('\n') {
        parser.line(line, base);
        base += line.len() + 1;
    }
    parser.finish()
}

impl<'s> InlineParser<'s> {
    pub(crate) fn new(shorthands: &'s Shorthands) -> Self {
        Self {
            shorthands,
            done: Vec::new(),
            open: Vec::new(),
            problems: Vec::new(),
        }
    }

    /// Whether nothing was read yet.
    pub(crate) fn is_empty(&self) -> bool {
        self.done.is_empty() && self.open.is_empty() && self.problems.is_empty()
    }

    /// Reads one more line of the paragraph, a line break between it and the last.
    pub(crate) fn line(&mut self, text: &str, base: usize) {
        if !self.is_empty() {
            self.text("\n", Span::new(base, base));
        }
        let mut cursor = Cursor::new(text, base);
        while let Some(c) = cursor.peek() {
            let start = cursor.offset();
            match c {
                '\\' => {
                    cursor.bump();
                    match cursor.peek().filter(|c| ESCAPABLE.contains(*c)) {
                        Some(c) => {
                            cursor.bump();
                            self.text(c.encode_utf8(&mut [0; 4]), cursor.span_from(start));
                        }
                        None => self.text("\\", cursor.span_from(start)),
                    }
                }
                '{' => {
                    if let Err(problem) = self.tag(&mut cursor) {
                        self.problems.push(problem);
                        // Go on after the tag to report what else is wrong.
                        if cursor.offset() == start {
                            cursor.bump();
                        }
                    }
                }
                '<' if cursor.rest().starts_with("<!--") => match cursor.rest().find("-->") {
                    Some(end) => {
                        let comment = commented(&cursor.rest()[..end + 3]).to_owned();
                        cursor.advance(end + 3);
                        self.push(InlineKind::Comment(comment), cursor.span_from(start));
                    }
                    None => {
                        cursor.advance(cursor.rest().len());
                        self.problems.push(Problem::new(
                            cursor.span_from(start),
                            "unterminated comment",
                        ));
                    }
                },
                _ => {
                    cursor.bump();
                    let rest = cursor.rest();
                    let len = rest.find(['\\', '{', '<']).unwrap_or(rest.len());
                    cursor.advance(len);
                    let read = start - base..cursor.offset() - base;
                    self.text(&text[read], cursor.span_from(start));
                }
            }
        }
    }

    /// The paragraph's content, or everything wrong with it.
    pub(crate) fn finish(mut self) -> Result<Vec<Inline>, Vec<Problem>> {
        for open in &self.open {
            self.problems.push(Problem::new(
                open.span,
                format!("`{{{0}}}` is never closed with `{{/{0}}}`", open.name),
            ));
        }
        if self.problems.is_empty() {
            Ok(self.done)
        } else {
            Err(self.problems)
        }
    }

    fn target(&mut self) -> &mut Vec<Inline> {
        match self.open.last_mut() {
            Some(open) => &mut open.children,
            None => &mut self.done,
        }
    }

    fn push(&mut self, kind: InlineKind, span: Span) {
        self.target().push(Inline {
            kind,
            span: Trivia(span),
        });
    }

    /// Appends literal text, extending the text before it.
    fn text(&mut self, text: &str, span: Span) {
        if let Some(Inline {
            kind: InlineKind::Text(last),
            span: at,
        }) = self.target().last_mut()
        {
            last.push_str(text);
            at.0 = at.0.to(span);
            return;
        }
        self.push(InlineKind::Text(text.to_owned()), span);
    }

    /// Reads a `{...}` tag, the cursor being on its brace.
    fn tag(&mut self, cursor: &mut Cursor<'_>) -> Result<(), Problem> {
        let start = cursor.offset();
        if cursor.eat("{{") {
            let Some(end) = cursor.rest().find("}}") else {
                cursor.advance(cursor.rest().len());
                return Err(Problem::new(
                    cursor.span_from(start),
                    "`{{` is never closed",
                ));
            };
            let path = cursor.rest()[..end].trim().to_owned();
            cursor.advance(end + 2);
            let span = cursor.span_from(start);
            if !is_var_path(&path) {
                return Err(Problem::new(span, format!("`{path}` is not a variable"))
                    .help("`{{...}}` shows one variable; compute with `@set` first"));
            }
            self.push(InlineKind::Var(path), span);
            return Ok(());
        }
        cursor.bump();
        let Some(end) = closing_brace(cursor.rest()) else {
            cursor.advance(cursor.rest().len());
            return Err(Problem::new(cursor.span_from(start), "`{` is never closed")
                .help("write a literal brace as `\\{`"));
        };
        let content_base = cursor.offset();
        let content = &cursor.rest()[..end];
        cursor.advance(end + 1);
        let span = cursor.span_from(start);

        if let Some(name) = content.strip_prefix('/') {
            return self.close(name.trim(), span);
        }
        let name_len = content.find(|c| !is_ident(c)).unwrap_or(content.len());
        let (name, rest) = content.split_at(name_len);
        let value = rest.strip_prefix('=').map(str::trim);
        let invalid = |message: &str| Err(Problem::new(span, message));
        match (name, rest) {
            ("w", "") => self.push(InlineKind::Pause(None), span),
            ("w", _) if value.is_some() => {
                // Seconds are the documented form; a unit is accepted too.
                let value = value.unwrap_or_default();
                let ms = if value.ends_with('s') {
                    parse_duration(value, span)?
                } else {
                    parse_duration(&format!("{value}s"), span)?
                };
                self.push(InlineKind::Pause(Some(ms)), span);
            }
            ("nw", "") => self.push(InlineKind::NoWait, span),
            ("shake", "") => return self.open("shake", 0.0, String::new(), span),
            ("wave", "") => return self.open("wave", 0.0, String::new(), span),
            ("b", "") => return self.open("b", 0.0, String::new(), span),
            ("i", "") => return self.open("i", 0.0, String::new(), span),
            ("font", _) => {
                let font = value.filter(|name| !name.is_empty() && name.chars().all(is_id));
                if font.is_none() {
                    let message = "`{font=...}` takes the name of a font, such as `letter`";
                    self.problems.push(Problem::new(span, message));
                }
                return self.open("font", 0.0, font.unwrap_or_default().to_owned(), span);
            }
            ("speed" | "size", _) => {
                let factor = value
                    .and_then(signed_decimal)
                    .filter(|n| (0.05..=20.0).contains(n));
                if factor.is_none() {
                    // Opened all the same, so its closing tag is not reported too.
                    let message = format!("`{{{name}=...}}` takes a factor such as `0.5`");
                    self.problems.push(Problem::new(span, message));
                }
                let name = if name == "speed" { "speed" } else { "size" };
                return self.open(name, factor.unwrap_or(1.0), String::new(), span);
            }
            ("color", _) => {
                let color = value.filter(|value| is_hex_color(value));
                if color.is_none() {
                    let message = "`{color=...}` takes a color such as `#ec4899`";
                    self.problems.push(Problem::new(span, message));
                }
                return self.open("color", 0.0, color.unwrap_or_default().to_owned(), span);
            }
            ("ruby", _) => {
                let parts = rest.strip_prefix(':').and_then(|rest| rest.split_once('|'));
                match parts.map(|(base, text)| (base.trim(), text.trim())) {
                    Some((base, text)) if !base.is_empty() && !text.is_empty() => {
                        let kind = InlineKind::Ruby {
                            base: base.to_owned(),
                            text: text.to_owned(),
                        };
                        self.push(kind, span);
                    }
                    _ => return invalid("a ruby annotation is written `{ruby:base|rt}`"),
                }
            }
            ("term", _) => {
                let parts = rest.strip_prefix(':').and_then(|rest| rest.split_once('|'));
                match parts.map(|(key, text)| (key.trim(), text.trim())) {
                    Some((key, text))
                        if !key.is_empty() && key.chars().all(is_id) && !text.is_empty() =>
                    {
                        let kind = InlineKind::Term {
                            key: key.to_owned(),
                            text: text.to_owned(),
                        };
                        self.push(kind, span);
                    }
                    _ => {
                        return invalid(
                            "words of the glossary are written `{term:<entry>|<words>}`",
                        );
                    }
                }
            }
            ("do", _) if rest.starts_with(':') => {
                let base = content_base + name_len + 1;
                let actions = parse_actions(&rest[1..], base, self.shorthands)?;
                if actions.is_empty() {
                    return invalid("`{do: ...}` needs a directive");
                }
                if let Some(action) = actions.iter().find(|action| !action.directive.is_staging()) {
                    let name = action.directive.name();
                    return Err(Problem::new(
                        *action.span,
                        format!("`@{name}` cannot run in the middle of a line"),
                    )
                    .help("`{do: ...}` takes staging directives: visuals, audio and `@hud`"));
                }
                self.push(InlineKind::Do(actions), span);
            }
            _ => {
                return Err(
                    Problem::new(span, format!("unknown inline tag `{{{content}}}`")).help(
                        format!("inline tags are {TAGS}; write a literal brace as `\\{{`"),
                    ),
                );
            }
        }
        Ok(())
    }

    fn open(
        &mut self,
        name: &'static str,
        factor: f64,
        value: String,
        span: Span,
    ) -> Result<(), Problem> {
        if self.open.len() == MAX_DEPTH {
            return Err(Problem::new(span, "inline tags nest too deep"));
        }
        self.open.push(Open {
            name,
            factor,
            value,
            span,
            children: Vec::new(),
        });
        Ok(())
    }

    fn close(&mut self, name: &str, span: Span) -> Result<(), Problem> {
        match self.open.pop() {
            Some(open) if open.name == name => {
                let children = open.children;
                let kind = match open.name {
                    "speed" => InlineKind::Speed(open.factor, children),
                    "size" => InlineKind::Size(open.factor, children),
                    "color" => InlineKind::Color(open.value, children),
                    "font" => InlineKind::Font(open.value, children),
                    "b" => InlineKind::Bold(children),
                    "i" => InlineKind::Italic(children),
                    "wave" => InlineKind::Wave(children),
                    _ => InlineKind::Shake(children),
                };
                self.push(kind, open.span.to(span));
                Ok(())
            }
            Some(open) => {
                let expected = open.name;
                self.open.push(open);
                Err(Problem::new(
                    span,
                    format!("expected `{{/{expected}}}` before `{{/{name}}}`"),
                ))
            }
            None => Err(Problem::new(span, format!("`{{/{name}}}` closes nothing"))),
        }
    }
}

/// The offset of the `}` ending a tag, skipping those in strings and those of
/// a `{{variable}}`.
fn closing_brace(text: &str) -> Option<usize> {
    let (mut quoted, mut escaped, mut past) = (false, false, 0);
    for (i, c) in text.char_indices() {
        match c {
            _ if i < past => {}
            '{' if !quoted && text[i..].starts_with("{{") => {
                past = text[i..].find("}}").map_or(past, |end| i + end + 2);
            }
            _ if escaped => escaped = false,
            '\\' if quoted => escaped = true,
            '"' => quoted = !quoted,
            '}' if !quoted => return Some(i),
            _ => {}
        }
    }
    None
}

/// Whether `text` is `#rgb`, `#rrggbb` or `#rrggbbaa`.
pub(crate) fn is_hex_color(text: &str) -> bool {
    text.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 3 | 6 | 8) && digits.chars().all(|c| c.is_ascii_hexdigit())
    })
}
