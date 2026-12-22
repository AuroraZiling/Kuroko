//! Byte spans, line/column lookup and equality-neutral metadata.

use std::ops::Deref;

use serde::{Deserialize, Serialize};

/// A half-open byte range `[start, end)` in a source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
pub struct Span {
    /// First byte of the range.
    pub start: usize,
    /// One past the last byte of the range.
    pub end: usize,
}

impl Span {
    /// A span covering `[start, end)`.
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end: end.max(start),
        }
    }

    /// The smallest span covering both `self` and `other`.
    pub fn to(self, other: Span) -> Span {
        Span::new(self.start.min(other.start), self.end.max(other.end))
    }

    /// Whether `offset` lies inside the span (the end is included, so a cursor
    /// placed right after the last character still counts).
    pub fn contains(self, offset: usize) -> bool {
        (self.start..=self.end).contains(&offset)
    }
}

/// Metadata that never takes part in equality: where a node was written and
/// how it was spaced, as opposed to what it says.
///
/// Two ASTs compare equal when they mean the same, so
/// `parse(format(parse(source))) == parse(source)` can be checked with `==`.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Trivia<T>(pub T);

impl<T> PartialEq for Trivia<T> {
    fn eq(&self, _other: &Self) -> bool {
        true
    }
}

impl<T> Eq for Trivia<T> {}

impl<T> Deref for Trivia<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

/// Maps byte offsets of one source text to 1-based lines and columns.
/// Columns count Unicode scalar values.
#[derive(Debug, Clone)]
pub struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    /// Indexes the line starts of `source`.
    pub fn new(source: &str) -> Self {
        let line_starts = std::iter::once(0)
            .chain(
                source
                    .bytes()
                    .enumerate()
                    .filter(|(_, b)| *b == b'\n')
                    .map(|(i, _)| i + 1),
            )
            .collect();
        Self { line_starts }
    }

    /// The 1-based `(line, column)` of `offset` in `source`, the text the index was built from.
    pub fn line_col(&self, source: &str, offset: usize) -> (u32, u32) {
        let mut offset = offset.min(source.len());
        while !source.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_starts.partition_point(|start| *start <= offset) - 1;
        let column = source[self.line_starts[line]..offset].chars().count();
        (line as u32 + 1, column as u32 + 1)
    }

    /// The byte offset of a 1-based `(line, column)`, clamped to the text.
    pub fn offset(&self, source: &str, line: u32, column: u32) -> usize {
        let index = (line.max(1) as usize - 1).min(self.line_starts.len() - 1);
        let start = self.line_starts[index];
        let text = source[start..].split('\n').next().unwrap_or_default();
        start
            + text
                .char_indices()
                .nth(column.max(1) as usize - 1)
                .map_or(text.len(), |(offset, _)| offset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_col_counts_characters_not_bytes() {
        let source = "你好\n世界 x";
        let index = LineIndex::new(source);
        assert_eq!(index.line_col(source, 0), (1, 1));
        assert_eq!(index.line_col(source, source.find('x').unwrap()), (2, 4));
        assert_eq!(index.offset(source, 2, 4), source.find('x').unwrap());
        assert_eq!(index.offset(source, 1, 99), "你好".len());
        assert_eq!(index.line_col(source, 9999), (2, 5));
    }
}
