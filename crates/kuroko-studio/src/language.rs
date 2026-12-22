//! The `.scene.md` language for NSH's `Editor`: its editing rules, and its
//! highlighting line by line.

use std::{
    ops::Range,
    time::{Duration, Instant},
};

use nsh_base::editor::{
    EditorHighlighter, EditorLanguage, EditorText, EditorTextEdit, EditorToken, EditorTokens,
    register_highlighter, register_language,
};

/// The language's name in `<Editor language>`.
pub const NAME: &str = "scene";

static SCENE: EditorLanguage = EditorLanguage::new("Scene")
    .aliases(&[NAME, "scene.md", "kuroko"])
    .extensions(&["scene.md"])
    .block_comment("<!--", "-->")
    .brackets(&[('{', '}'), ('(', ')'), ('[', ']')])
    .auto_close(&[('{', '}'), ('(', ')'), ('[', ']'), ('"', '"')])
    .word_chars("-.")
    .tab_size(2)
    .string_quotes("\"")
    .indent_after(|_, code| {
        ["@if", "@elif", "@else"]
            .iter()
            .any(|word| starts(code, word))
    })
    .outdent(|_, text| {
        ["@elif", "@else", "@endif"]
            .iter()
            .any(|word| starts(text, word))
    });

fn starts(text: &str, word: &str) -> bool {
    text.strip_prefix(word)
        .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'))
}

/// Teaches the engine's editors the language.
pub fn register() {
    register_language(&SCENE);
    register_highlighter(NAME, || Box::new(Highlighter::default()));
}

/// What a line starts inside of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nothing but blank lines came before.
    Top,
    /// The YAML header.
    Header,
    Script,
    /// A comment that goes on.
    Comment,
}

/// Colors lines from the top, remembering what each starts inside of.
#[derive(Debug)]
struct Highlighter {
    /// The state and the byte offset at the start of each line that is known;
    /// the last one is the first line without tokens.
    lines: Vec<(State, usize)>,
    line: String,
}

impl Default for Highlighter {
    fn default() -> Self {
        Self {
            lines: vec![(State::Top, 0)],
            line: String::new(),
        }
    }
}

impl EditorHighlighter for Highlighter {
    fn edited(&mut self, edit: &EditorTextEdit) {
        self.lines.truncate(edit.first_line + 1);
    }

    fn highlight(
        &mut self,
        text: &EditorText,
        last_line: usize,
        budget: Duration,
        tokens: &mut EditorTokens,
    ) -> bool {
        let began = Instant::now();
        loop {
            let at = self.frontier();
            let (state, offset) = self.lines[at];
            if at > last_line || offset > text.len() {
                return true;
            }
            let mut line = std::mem::take(&mut self.line);
            let more = text.read_line(offset, &mut line);
            let content = line.trim_end_matches(['\n', '\r']);
            let (found, next) = tokens_of(content, state);
            tokens.line(at, found);
            // Past the end there is no line to start.
            let start = if more {
                offset + line.len()
            } else {
                usize::MAX
            };
            self.lines.push((next, start));
            self.line = line;
            if began.elapsed() > budget {
                return self.frontier() > last_line;
            }
        }
    }

    fn frontier(&self) -> usize {
        self.lines.len() - 1
    }

    fn guess(
        &mut self,
        text: &EditorText,
        first_line: usize,
        offset: usize,
        last_line: usize,
        tokens: &mut EditorTokens,
    ) -> bool {
        let (mut state, mut offset) = (State::Script, offset);
        let mut line = String::new();
        for at in first_line..=last_line {
            let more = text.read_line(offset, &mut line);
            let (found, next) = tokens_of(line.trim_end_matches(['\n', '\r']), state);
            tokens.line(at, found);
            if !more {
                break;
            }
            state = next;
            offset += line.len();
        }
        true
    }
}

type Tokens = Vec<(Range<usize>, EditorToken)>;

/// The tokens of a line, and what the next one starts inside of.
fn tokens_of(line: &str, state: State) -> (Tokens, State) {
    let mut scan = Scan {
        line,
        at: 0,
        tokens: Vec::new(),
        open: false,
    };
    scan.blanks();
    match state {
        State::Top if scan.rest().is_empty() => return (scan.tokens, State::Top),
        State::Top if line.trim() == "---" => {
            scan.rest_as(EditorToken::Comment);
            return (scan.tokens, State::Header);
        }
        State::Header if line.trim() == "---" => {
            scan.rest_as(EditorToken::Comment);
            return (scan.tokens, State::Script);
        }
        State::Header => {
            scan.yaml();
            return (scan.tokens, State::Header);
        }
        State::Comment => scan.comment(),
        State::Top | State::Script => scan.block(),
    }
    let next = if scan.open {
        State::Comment
    } else {
        State::Script
    };
    (scan.tokens, next)
}

struct Scan<'a> {
    line: &'a str,
    at: usize,
    tokens: Tokens,
    /// A comment goes on in the next line.
    open: bool,
}

impl<'a> Scan<'a> {
    fn rest(&self) -> &'a str {
        &self.line[self.at..]
    }

    fn take(&mut self, length: usize, token: EditorToken) {
        self.tokens.push((self.at..self.at + length, token));
        self.at += length;
    }

    fn rest_as(&mut self, token: EditorToken) {
        self.take(self.rest().len(), token);
    }

    fn blanks(&mut self) {
        let rest = self.rest();
        self.at += rest.len() - rest.trim_start().len();
    }

    /// The length of the word at the cursor.
    fn word(&self) -> usize {
        let rest = self.rest();
        rest.find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.' | '-')))
            .unwrap_or(rest.len())
    }

    fn skip(&mut self) {
        self.at += self.rest().chars().next().map_or(0, char::len_utf8);
    }

    /// The rest of a comment, up to its end or the line's.
    fn comment(&mut self) {
        match self.rest().find("-->") {
            Some(end) => {
                self.take(end + 3, EditorToken::Comment);
                self.inline(false);
            }
            None => {
                self.open = true;
                self.rest_as(EditorToken::Comment);
            }
        }
    }

    fn yaml(&mut self) {
        let rest = self.rest();
        if rest.starts_with('#') {
            self.rest_as(EditorToken::Comment);
            return;
        }
        if let Some(colon) = rest.find(':') {
            self.take(colon, EditorToken::Attr);
            self.at += 1;
        }
        self.arguments();
    }

    fn block(&mut self) {
        let rest = self.rest();
        if rest.starts_with("<!--") {
            self.comment();
        } else if rest.starts_with('#') {
            self.rest_as(EditorToken::Title);
        } else if rest.starts_with('@') {
            self.directive();
        } else if let Some(name) = rest.strip_prefix("**") {
            let length = name.find("**").map_or(rest.len(), |end| end + 4);
            self.take(length, EditorToken::Title);
            self.speaker();
            self.inline(false);
        } else if rest.starts_with("- ") {
            self.take(1, EditorToken::Keyword);
            self.inline(true);
        } else {
            self.inline(false);
        }
    }

    /// `as "name" (expression, voice=key):`
    fn speaker(&mut self) {
        while !self.rest().is_empty() {
            let rest = self.rest();
            if rest.starts_with(':') {
                self.at += 1;
                return;
            } else if rest.starts_with('"') {
                self.string();
            } else if rest.starts_with(|c: char| c.is_alphanumeric()) {
                let length = self.word();
                let token = match &rest[..length] {
                    "as" => EditorToken::Keyword,
                    _ => EditorToken::Attr,
                };
                self.take(length, token);
            } else {
                self.skip();
            }
        }
    }

    fn directive(&mut self) {
        self.at += 1;
        let name = self.word();
        self.at -= 1;
        self.take(name + 1, EditorToken::Keyword);
        self.arguments();
    }

    /// What follows a directive's name, up to the end or a `;`.
    fn arguments(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            let rest = self.rest();
            if rest.starts_with("<!--") {
                self.comment();
            } else if c == '"' {
                self.string();
            } else if c == '@' {
                self.directive();
                return;
            } else if c == '#' {
                self.at += 1;
                let length = self.word();
                self.at -= 1;
                self.take(length + 1, EditorToken::Title);
            } else if rest.starts_with("->") {
                self.take(2, EditorToken::Keyword);
            } else if c.is_ascii_digit() {
                self.take(self.word(), EditorToken::Number);
            } else if c.is_alphabetic() || c == '_' {
                let length = self.word();
                let after = &rest[length..];
                let is_option = after.starts_with('=') && !after.starts_with("==");
                if is_option {
                    self.take(length, EditorToken::Attr);
                } else if ["true", "false"].contains(&&rest[..length]) {
                    self.take(length, EditorToken::Number);
                } else if after.starts_with('(') {
                    self.take(length, EditorToken::Built);
                } else {
                    self.at += length;
                }
            } else {
                self.skip();
            }
        }
    }

    fn string(&mut self) {
        let mut escaped = false;
        let end = self.rest()[1..].char_indices().find(|(_, c)| {
            let ends = *c == '"' && !escaped;
            escaped = *c == '\\' && !escaped;
            ends
        });
        let length = end.map_or(self.rest().len(), |(end, _)| end + 2);
        self.take(length, EditorToken::String);
    }

    /// Text with tags. In an option it ends with what the option does.
    fn inline(&mut self, option: bool) {
        while !self.rest().is_empty() {
            let rest = self.rest();
            if rest.starts_with('\\') {
                self.skip();
                self.skip();
            } else if rest.starts_with("<!--") {
                self.comment();
            } else if rest.starts_with('{') {
                let (end, token) = match rest.starts_with("{{") {
                    true => (rest.find("}}").map(|end| end + 2), EditorToken::Attr),
                    false => (rest.find('}').map(|end| end + 1), EditorToken::Built),
                };
                self.take(end.unwrap_or(rest.len()), token);
            } else if option && rest.starts_with("->") {
                self.take(2, EditorToken::Keyword);
                self.arguments();
            } else if option && rest.starts_with('[') {
                self.at += 1;
                let name = self.word();
                self.take(name, EditorToken::Keyword);
            } else if option && rest.starts_with('"') {
                self.string();
            } else {
                self.skip();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The marked parts of a line with a letter for their token.
    fn marked(line: &str, state: State) -> (String, State) {
        let (tokens, next) = tokens_of(line, state);
        let words = tokens.into_iter().map(|(range, token)| {
            let letter = match token {
                EditorToken::Comment => 'c',
                EditorToken::Keyword => 'k',
                EditorToken::String => 's',
                EditorToken::Number => 'n',
                EditorToken::Title => 't',
                EditorToken::Attr => 'a',
                EditorToken::Built => 'b',
                _ => '?',
            };
            format!("{letter}:{}", &line[range])
        });
        (words.collect::<Vec<_>>().join(" "), next)
    }

    fn script(line: &str) -> String {
        marked(line, State::Script).0
    }

    #[test]
    fn directives() {
        assert_eq!(
            script("@show rin/smile at=(0.5, 1) enter=fade(0.4s) wait <!-- x -->"),
            "k:@show a:at n:0.5 n:1 a:enter b:fade n:0.4s c:<!-- x -->"
        );
        assert_eq!(script("  @jump ch02#end"), "k:@jump t:#end");
        assert_eq!(
            script("@bg school \"A \\\"class\\\"\""),
            "k:@bg s:\"A \\\"class\\\"\""
        );
    }

    #[test]
    fn lines_of_a_story() {
        assert_eq!(
            script("**Rin** (smile, voice=v1): Hi {{player.name}} {w=0.3}\\{no}."),
            "t:**Rin** a:smile a:voice a:v1 a:{{player.name}} b:{w=0.3}"
        );
        assert_eq!(
            script("- Go [if: a > 1] -> @set a += 1; @jump #end"),
            "k:- k:if k:-> k:@set n:1 k:@jump t:#end"
        );
        assert_eq!(script("你好 -> \"x\""), "");
    }

    #[test]
    fn headers_and_comments_go_on() {
        assert_eq!(marked("---", State::Top), ("c:---".into(), State::Header));
        let id = marked("id: \"demo\"", State::Header);
        assert_eq!(id, ("a:id s:\"demo\"".into(), State::Header));
        assert_eq!(marked("---", State::Header).1, State::Script);
        assert_eq!(marked("<!-- a", State::Script).1, State::Comment);
        let end = marked("b --> {w}", State::Comment);
        assert_eq!(end, ("c:b --> b:{w}".into(), State::Script));
    }
}
