//! Places in a text as the editors count them.

use serde::{Deserialize, Serialize};

/// A line and a column from 0, the column in UTF-16 code units, as NSH's
/// `Editor` and language servers count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub struct Position {
    /// The line.
    pub line: usize,
    /// The column.
    pub column: usize,
}

/// A part of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Range {
    /// Where it starts.
    pub start: Position,
    /// Where it ends.
    pub end: Position,
}

impl Position {
    /// The place of byte `offset` in `text`.
    pub fn of(text: &str, offset: usize) -> Self {
        let mut offset = offset.min(text.len());
        while !text.is_char_boundary(offset) {
            offset -= 1;
        }
        let before = &text[..offset];
        let start = before.rfind('\n').map_or(0, |newline| newline + 1);
        Self {
            line: before.bytes().filter(|byte| *byte == b'\n').count(),
            column: before[start..].encode_utf16().count(),
        }
    }

    /// The byte this place is at, within `text` and its line.
    pub fn offset(self, text: &str) -> usize {
        let mut start = 0;
        for _ in 0..self.line {
            match text[start..].find('\n') {
                Some(newline) => start += newline + 1,
                None => return text.len(),
            }
        }
        let line = text[start..].split('\n').next().unwrap_or_default();
        let mut units = 0;
        for (at, c) in line.char_indices() {
            if units >= self.column {
                return start + at;
            }
            units += c.len_utf16();
        }
        start + line.len()
    }
}

/// The lines of a text, for finding many places in it.
pub struct Lines<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    /// The lines of `text`.
    pub fn new(text: &'a str) -> Self {
        let newlines = text.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            text,
            starts: std::iter::once(0).chain(newlines).collect(),
        }
    }

    /// The place of byte `offset`.
    pub fn position(&self, offset: usize) -> Position {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.starts.partition_point(|start| *start <= offset) - 1;
        let before = &self.text[self.starts[line]..offset];
        Position {
            line,
            column: before.encode_utf16().count(),
        }
    }

    /// The bytes `start..end`.
    pub fn range(&self, start: usize, end: usize) -> Range {
        Range {
            start: self.position(start),
            end: self.position(end),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_count_utf16() {
        let text = "ab\n𝄞你x\n";
        let x = text.find('x').expect("it is there");
        let place = Position::of(text, x);
        assert_eq!((place.line, place.column), (1, 3));
        assert_eq!(place.offset(text), x);
        assert_eq!(Lines::new(text).position(x), place);
        assert_eq!(
            Lines::new(text).position(99),
            Position { line: 2, column: 0 }
        );
        let past = Position {
            line: 1,
            column: 99,
        };
        assert_eq!(past.offset(text), x + 1);
        assert_eq!(Position { line: 9, column: 0 }.offset(text), text.len());
    }
}
