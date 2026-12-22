//! A character cursor over a fragment of a source file.

use crate::span::Span;

/// Scans `text`, a fragment starting at byte `base` of its file, producing
/// spans in file offsets.
#[derive(Debug, Clone)]
pub(crate) struct Cursor<'a> {
    text: &'a str,
    base: usize,
    pos: usize,
}

impl<'a> Cursor<'a> {
    pub(crate) fn new(text: &'a str, base: usize) -> Self {
        Self { text, base, pos: 0 }
    }

    /// The text not consumed yet.
    pub(crate) fn rest(&self) -> &'a str {
        &self.text[self.pos..]
    }

    /// The file offset of the next character.
    pub(crate) fn offset(&self) -> usize {
        self.base + self.pos
    }

    pub(crate) fn at_end(&self) -> bool {
        self.pos == self.text.len()
    }

    pub(crate) fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    pub(crate) fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    pub(crate) fn advance(&mut self, bytes: usize) {
        self.pos += bytes;
        debug_assert!(self.text.is_char_boundary(self.pos));
    }

    pub(crate) fn eat(&mut self, token: &str) -> bool {
        let found = self.rest().starts_with(token);
        if found {
            self.pos += token.len();
        }
        found
    }

    pub(crate) fn skip_spaces(&mut self) {
        self.take_while(char::is_whitespace);
    }

    pub(crate) fn take_while(&mut self, accept: impl Fn(char) -> bool) -> &'a str {
        let rest = self.rest();
        let len = rest.find(|c| !accept(c)).unwrap_or(rest.len());
        self.pos += len;
        &rest[..len]
    }

    /// The span from file offset `start` to the cursor.
    pub(crate) fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.offset())
    }

    /// The span of the next character, or an empty one at the end.
    pub(crate) fn here(&self) -> Span {
        let start = self.offset();
        Span::new(start, start + self.peek().map_or(0, char::len_utf8))
    }

    /// Reads a double-quoted string, the cursor being on its opening quote.
    /// `Err` holds the span of the unterminated string or the bad escape.
    pub(crate) fn string(&mut self) -> Result<String, (Span, String)> {
        let start = self.offset();
        self.bump();
        let mut value = String::new();
        loop {
            let at = self.offset();
            match self.bump() {
                None => return Err((self.span_from(start), "unterminated string".to_owned())),
                Some('"') => return Ok(value),
                Some('\\') => match self.bump() {
                    Some('n') => value.push('\n'),
                    Some(c @ ('"' | '\\')) => value.push(c),
                    Some(c) => {
                        return Err((
                            self.span_from(at),
                            format!("unknown escape `\\{c}` in a string"),
                        ));
                    }
                    None => {
                        return Err((self.span_from(start), "unterminated string".to_owned()));
                    }
                },
                Some(c) => value.push(c),
            }
        }
    }
}

/// `value` as a double-quoted literal [`Cursor::string`] reads back.
pub(crate) fn quote(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for c in value.chars() {
        match c {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            '\n' => quoted.push_str("\\n"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

/// Whether `c` may start an identifier (a variable segment, a name).
pub(crate) fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

/// Whether `c` may continue an identifier.
pub(crate) fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether `path` is a variable path: identifiers joined by single dots.
pub(crate) fn is_var_path(path: &str) -> bool {
    path.split('.')
        .all(|segment| segment.starts_with(is_ident_start) && segment.chars().all(is_ident))
}

/// Whether `c` may appear in an id (labels, scenes, characters, endings).
pub(crate) fn is_id(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.')
}

/// Whether `c` may appear in an asset key.
pub(crate) fn is_key(c: char) -> bool {
    is_id(c) || c == '/'
}
