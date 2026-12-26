//! Prose that was written elsewhere, as lines of a scene.
//!
//! A manuscript says who speaks in more than one way: `Rin: Hello`, `凛：` with
//! a wide colon, `凛「……」`, `【凛】`. What says so is found here, with how sure
//! it is, and nothing is decided: every paragraph comes both as what somebody
//! says and as the prose it is, for whoever pastes it to choose. Words are never
//! changed. Script among them stays script, and what is no script anybody knows
//! stays the text it is.

use std::collections::BTreeSet;

use kuroko_project::{Project, Scene};
use kuroko_script::{Shorthands, display_width};
use serde::Serialize;
use serde_json::{Value, json};

use crate::document::{Block, Doc, DocBlock, LeafKind, text_nodes};

/// What stands for a paragraph while the script around it is read.
const TOKEN: (char, char) = ('\u{e000}', '\u{e001}');
const COLONS: [char; 3] = [':', '：', '﹕'];
/// The longest that a name is taken for one.
const LONGEST_NAME: usize = 24;
/// How wide the lines of a text are at least that was broken to fit a page.
const PAGE: usize = 45;

/// Somebody a name can mean.
#[derive(Debug, Clone)]
pub(crate) struct Person {
    pub(crate) id: String,
    /// Everything they are called.
    pub(crate) names: Vec<String>,
}

/// What is in the game already.
#[derive(Debug, Default)]
pub(crate) struct Around {
    pub(crate) people: Vec<Person>,
    /// The frozen ids that are taken.
    pub(crate) ids: BTreeSet<String>,
    /// The labels of the scene it goes into.
    pub(crate) labels: BTreeSet<String>,
    pub(crate) own: Shorthands,
}

/// A text as it was understood.
#[derive(Debug, Serialize)]
pub(crate) struct Manuscript {
    pub(crate) pieces: Vec<Piece>,
    /// Who seems to speak, in the order they do.
    pub(crate) names: Vec<Name>,
    /// Whether every line of it is a paragraph.
    pub(crate) lines: bool,
    /// The ids and labels that were taken: a line has none now, a label
    /// another one.
    pub(crate) taken: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Piece {
    /// A block of script, as the visual editor has it.
    Node(Value),
    /// A paragraph.
    Part(Part),
}

/// A paragraph, as both things that it can be.
#[derive(Debug, Serialize)]
pub(crate) struct Part {
    id: Option<String>,
    /// Where it is in the text, from 0.
    line: usize,
    /// As it was written.
    text: String,
    /// All of it as inline nodes.
    plain: Vec<Value>,
    said: Option<Said>,
}

/// What somebody says.
#[derive(Debug, Serialize)]
pub(crate) struct Said {
    /// Which of the names.
    name: usize,
    /// What is in brackets after the name.
    note: Option<String>,
    /// What a script says about the speaker besides their name.
    attrs: Value,
    words: Vec<Value>,
}

/// A name that somebody seems to speak under.
#[derive(Debug, Serialize)]
pub(crate) struct Name {
    pub(crate) written: String,
    /// The ids of those it can mean: one is sure, and none is new.
    pub(crate) who: Vec<String>,
    /// How many paragraphs are theirs.
    pub(crate) count: usize,
    /// Whether more than a colon in one paragraph says that it is a name.
    pub(crate) likely: bool,
    /// The first thing they say.
    pub(crate) says: String,
}

/// The start of a paragraph that says who speaks.
#[derive(Debug, PartialEq)]
struct Header<'a> {
    name: &'a str,
    note: Option<&'a str>,
    words: &'a str,
    /// How it is written says that it is a name, whatever the name is.
    clear: bool,
    /// It is one only if somebody is called that.
    known_only: bool,
}

/// What the scene in `file` has around it. `own` are the ids that the text
/// brings back to where they were.
pub(crate) fn around(project: &Project, file: &str, own: &[String]) -> Around {
    let people = project.cast.iter().map(|person| Person {
        id: person.id.clone(),
        names: [&person.id, &person.name]
            .into_iter()
            .chain(&person.aliases)
            .cloned()
            .collect(),
    });
    let ids = ids(project.scenes()).filter(|id| !own.contains(id));
    let labels = project.scene_in(file).into_iter();
    Around {
        people: people.collect(),
        ids: ids.collect(),
        labels: labels
            .flat_map(|scene| &scene.ast.labels)
            .map(|label| label.id.clone())
            .collect(),
        own: project.shorthands.clone(),
    }
}

/// The frozen ids of scenes.
pub(crate) fn ids<'a>(scenes: impl Iterator<Item = &'a Scene>) -> impl Iterator<Item = String> {
    scenes
        .flat_map(|scene| scene.beats())
        .flat_map(|label| &label.beats)
        .filter_map(|beat| beat.id.clone())
}

/// A name as it is compared: without the difference between wide and narrow
/// letters, large and small ones, and the spaces around it.
fn folded(name: &str) -> String {
    let narrow = |c: char| match c {
        '\u{3000}' => ' ',
        '！'..='～' => char::from_u32(c as u32 - 0xfee0).unwrap_or(c),
        c => c,
    };
    let words: String = name.chars().map(narrow).collect();
    words
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn matching(people: &[Person], name: &str) -> Vec<String> {
    let wanted = folded(name);
    let called = |person: &&Person| person.names.iter().any(|known| folded(known) == wanted);
    let found = people.iter().filter(called);
    found.map(|person| person.id.clone()).collect()
}

/// Whether words can be a name: a few, and nothing that a sentence has.
fn is_name(name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || c.is_whitespace() || "'’.-·・_&＆＝".contains(c);
    name.starts_with(char::is_alphabetic)
        && name.chars().count() <= LONGEST_NAME
        && name.split_whitespace().count() <= 3
        && name.chars().all(part)
}

/// Takes what is in brackets off the end of a name: `Rin (smile)`.
fn noted(name: &str) -> (&str, Option<&str>) {
    let name = name.trim();
    for (open, close) in [('(', ')'), ('（', '）')] {
        let inside = name
            .strip_suffix(close)
            .and_then(|name| name.split_once(open));
        if let Some((name, note)) = inside.filter(|(_, note)| !note.trim().is_empty()) {
            return (name.trim_end(), Some(note.trim()));
        }
    }
    (name, None)
}

fn made<'a>(name: &'a str, words: &'a str, clear: bool, known_only: bool) -> Option<Header<'a>> {
    let (name, note) = noted(name);
    is_name(name).then_some(Header {
        name,
        note,
        words: words.trim(),
        clear,
        known_only,
    })
}

fn header(text: &str) -> Option<Header<'_>> {
    let text = text.trim();
    // `**Rin:** Hello`, and `**Rin**： Hello`.
    if let Some((name, rest)) = text
        .strip_prefix("**")
        .and_then(|rest| rest.split_once("**"))
    {
        if let Some(name) = name.trim_end().strip_suffix(COLONS) {
            return made(name, rest, true, false);
        }
        let (between, words) = rest.split_once(COLONS)?;
        let (left, note) = noted(between);
        let (name, _) = noted(name);
        let found = made(name, words, true, false)?;
        return left.is_empty().then_some(Header { note, ..found });
    }
    for (open, close) in [('【', '】'), ('[', ']'), ('［', '］')] {
        let inside = text
            .strip_prefix(open)
            .and_then(|rest| rest.split_once(close));
        if let Some((name, rest)) = inside {
            let rest = rest.trim_start();
            return made(name, rest.strip_prefix(COLONS).unwrap_or(rest), true, false);
        }
    }
    let (at, sign) = text
        .char_indices()
        .find(|(_, c)| COLONS.contains(c) || "「『“\"".contains(*c))?;
    let after = &text[at + sign.len_utf8()..];
    if !COLONS.contains(&sign) {
        let close = match sign {
            '「' => '」',
            '『' => '』',
            '“' => '”',
            _ => '"',
        };
        let whole = after.trim_end_matches(['。', '.']).ends_with(close);
        let japanese = matches!(sign, '「' | '『');
        // `彼は「はい」` goes on with a sentence.
        let sentence = text[..at]
            .trim_end()
            .ends_with(|c| "はがもとにをてでへのらりし、".contains(c));
        return made(
            &text[..at],
            &text[at..],
            japanese && !sentence,
            !japanese || sentence,
        )
        .filter(|_| whole);
    }
    // `12:30`, `https://`.
    let next = after.chars().next();
    if sign == ':' && next.is_some_and(|c| c.is_ascii_digit() || c == '/') {
        return None;
    }
    let tight = sign == ':' && next.is_some_and(|c| c.is_ascii_alphanumeric());
    let quoted = after.trim_start().starts_with(['「', '『', '“', '"']);
    made(&text[..at], after, quoted, tight)
}

/// A header that says something here: `known_only` ones are of nobody new.
fn header_in<'a>(text: &'a str, people: &[Person]) -> Option<Header<'a>> {
    header(text).filter(|header| !header.known_only || !matching(people, header.name).is_empty())
}

fn is_script(line: &str, choosing: bool) -> bool {
    let label = line
        .strip_prefix("##")
        .is_some_and(|rest| !rest.starts_with('#'));
    let directive = line
        .strip_prefix('@')
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_alphabetic()));
    let comment = line.starts_with("<!--")
        && line
            .split_once("-->")
            .is_none_or(|(_, after)| after.trim().is_empty());
    label || directive || comment || choosing && line.starts_with("- ")
}

/// A piece of the text before it is read.
enum Chunk<'a> {
    Script(&'a str),
    Blank,
    Prose { line: usize, lines: Vec<&'a str> },
}

fn chunks(text: &str) -> Vec<Chunk<'_>> {
    let mut chunks: Vec<Chunk<'_>> = Vec::new();
    let mut choosing = false;
    // What ends the script that is being read, whatever is in it.
    let mut until: Option<&str> = None;
    let first = text.lines().position(|line| !line.trim().is_empty());
    for (at, line) in text.lines().enumerate() {
        let words = line.trim();
        if let Some(end) = until {
            chunks.push(Chunk::Script(line));
            if (end == "---" && words == end) || (end != "---" && words.contains(end)) {
                until = None;
            }
            continue;
        }
        if words == "---" && Some(at) == first {
            let ends = text.lines().skip(at + 1).any(|line| line.trim() == "---");
            if ends {
                until = Some("---");
                chunks.push(Chunk::Script(words));
                continue;
            }
        }
        if words.is_empty() {
            chunks.push(Chunk::Blank);
        } else if is_script(words, choosing) {
            if words.starts_with("<!--") {
                let closed = text.lines().skip(at).any(|line| line.contains("-->"));
                until = (!words.contains("-->") && closed).then_some("-->");
            } else {
                choosing = words.starts_with("- ") || words.starts_with("@choice");
            }
            chunks.push(Chunk::Script(words));
        } else {
            choosing = false;
            match chunks.last_mut() {
                Some(Chunk::Prose { lines, .. }) => lines.push(words),
                _ => chunks.push(Chunk::Prose {
                    line: at,
                    lines: vec![words],
                }),
            }
        }
    }
    chunks
}

/// Whether the lines of a text were broken to fit a page: most that another one
/// follows are long, and end in the middle of a sentence.
fn is_wrapped(chunks: &[Chunk<'_>], people: &[Person]) -> bool {
    let (mut broken, mut all) = (0, 0);
    for chunk in chunks {
        let Chunk::Prose { lines, .. } = chunk else {
            continue;
        };
        for pair in lines.windows(2) {
            let ends = pair[0].ends_with(|c| ".!?。！？…”」』\"".contains(c));
            let page = display_width(pair[0]) >= PAGE;
            all += 1;
            broken += usize::from(page && !ends && header_in(pair[1], people).is_none());
        }
    }
    broken * 2 > all
}

/// Two lines of a paragraph as one: with a space, where words have them.
fn joined(lines: &[&str]) -> String {
    let wide = |c: Option<char>| c.is_some_and(|c| c > '\u{2e80}');
    let mut all = String::new();
    for line in lines {
        if !all.is_empty() && !(wide(all.chars().last()) && wide(line.chars().next())) {
            all.push(' ');
        }
        all.push_str(line);
    }
    all
}

/// The paragraphs of lines that stand together, by the line each starts at.
fn paragraphs(first: usize, lines: &[&str], each: bool, people: &[Person]) -> Vec<(usize, String)> {
    let mut found: Vec<(usize, Vec<&str>)> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let goes_on = found.last().is_some_and(|(_, before)| {
            // A name alone is of the line below it.
            let named = before.len() == 1
                && header(before[0]).is_some_and(|header| header.words.is_empty());
            let speaks =
                header(line).is_some_and(|header| !matching(people, header.name).is_empty());
            !speaks && (named || !each)
        });
        match found.last_mut().filter(|_| goes_on) {
            Some((_, before)) => before.push(line),
            None => found.push((first + at, vec![line])),
        }
    }
    let whole = found.into_iter();
    whole.map(|(at, lines)| (at, joined(&lines))).collect()
}

/// Another name for a label that is taken.
fn free(label: &str, taken: &BTreeSet<String>) -> String {
    (2..)
        .map(|n| format!("{label}_{n}"))
        .find(|label| !taken.contains(label))
        .unwrap_or_default()
}

/// A line of script with labels called anew.
fn renamed(line: &str, labels: &[(String, String)]) -> String {
    let is_id = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.');
    let mut out = String::new();
    let mut quoted = false;
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        quoted ^= c == '"';
        let end = |label: &str| !rest[1 + label.len()..].starts_with(is_id);
        let label = labels
            .iter()
            .filter(|_| c == '#' && !quoted && !out.ends_with(is_id))
            .find(|(label, _)| rest[1..].starts_with(label.as_str()) && end(label));
        match label {
            Some((label, new)) => {
                out = out + "#" + new;
                rest = &rest[1 + label.len()..];
            }
            None => {
                out.push(c);
                rest = &rest[c.len_utf8()..];
            }
        }
    }
    out
}

/// The label that a line of script starts.
fn label_of(line: &str) -> Option<&str> {
    let rest = line.strip_prefix("##")?;
    let id = rest.split('|').next()?.trim();
    (!id.is_empty() && !id.contains(char::is_whitespace)).then_some(id)
}

/// Reads `text`. `each` says whether every line is a paragraph; without it that
/// is told from the text.
pub(crate) fn read(text: &str, each: Option<bool>, around: &Around) -> Manuscript {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let chunks = chunks(&text);
    let people = &around.people;
    let each = each.unwrap_or_else(|| !is_wrapped(&chunks, people));
    let mut taken = Vec::new();

    // Labels that are there already, or twice in the text.
    let mut labels = around.labels.clone();
    let mut anew: Vec<(String, String)> = Vec::new();
    let mut sources: Vec<String> = Vec::new();
    for chunk in &chunks {
        let Chunk::Script(line) = chunk else { continue };
        let Some(label) = label_of(line) else {
            sources.push((*line).to_owned());
            continue;
        };
        if labels.insert(label.to_owned()) {
            sources.push((*line).to_owned());
            continue;
        }
        let new = free(label, &labels);
        labels.insert(new.clone());
        sources.push(line.replacen(label, &new, 1));
        taken.push(label.to_owned());
        if !anew.iter().any(|(known, _)| known == label) {
            anew.push((label.to_owned(), new));
        }
    }

    let mut parts: Vec<(usize, String)> = Vec::new();
    let mut source = String::new();
    let mut sources = sources.into_iter();
    for chunk in &chunks {
        match chunk {
            Chunk::Blank => source.push('\n'),
            Chunk::Script(_) => {
                let line = sources.next().unwrap_or_default();
                source += &match line.starts_with(['@', '-']) {
                    true => renamed(&line, &anew),
                    false => line,
                };
                source.push('\n');
            }
            Chunk::Prose { line, lines } => {
                for part in paragraphs(*line, lines, each, people) {
                    source += &format!("{}{}{}\n\n", TOKEN.0, parts.len(), TOKEN.1);
                    parts.push(part);
                }
            }
        }
    }
    // What is before the first label is no script by itself.
    let whole = source.trim_start().starts_with("---");
    let doc = match whole {
        true => Doc::read(&source, &around.own).doc,
        false => Doc::read(&format!("## pasted\n\n{source}"), &around.own).doc,
    };

    let mut ids = around.ids.clone();
    let mut reader = Reader {
        around,
        names: Vec::new(),
    };
    let mut pieces = Vec::new();
    for (at, mut block) in doc.blocks.into_iter().enumerate() {
        if matches!(block.kind, Block::Header(_)) || at == 0 && !whole {
            continue;
        }
        if let Some(id) = block.id.take() {
            match ids.insert(id.clone()) {
                true => block.id = Some(id),
                false => taken.push(id),
            }
        }
        if let Some((line, text)) = token(&block).and_then(|at| parts.get(at)) {
            pieces.push(Piece::Part(reader.part(block.id, *line, text)));
            continue;
        }
        if let Block::Raw(raw) = &mut block.kind {
            for (at, (_, text)) in parts.iter().enumerate() {
                *raw = raw.replace(&format!("{}{at}{}", TOKEN.0, TOKEN.1), text);
            }
        }
        pieces.push(Piece::Node(block.to_json()));
    }
    for name in &mut reader.names {
        name.likely |= name.count > 1;
    }
    Manuscript {
        pieces,
        names: reader.names,
        lines: each,
        taken,
    }
}

/// Which paragraph a block stands for.
fn token(block: &DocBlock) -> Option<usize> {
    let Block::Narration(leaves) = &block.kind else {
        return None;
    };
    let [leaf] = leaves.as_slice() else {
        return None;
    };
    let LeafKind::Text(text) = &leaf.kind else {
        return None;
    };
    let inside = text.strip_prefix(TOKEN.0)?.strip_suffix(TOKEN.1)?;
    inside.parse().ok()
}

struct Reader<'a> {
    around: &'a Around,
    names: Vec<Name>,
}

impl Reader<'_> {
    fn part(&mut self, id: Option<String>, line: usize, text: &str) -> Part {
        Part {
            id,
            line,
            text: text.to_owned(),
            plain: text_nodes(text, &self.around.own),
            said: self.said(text),
        }
    }

    fn said(&mut self, text: &str) -> Option<Said> {
        let own = &self.around.own;
        // As a script writes it, with all that it can say.
        if text.starts_with("**") {
            let read = Doc::read(&format!("## pasted\n\n{text}\n"), own).doc;
            if let [_, DocBlock { kind, .. }] = read.blocks.as_slice()
                && let Block::Dialogue { speaker, .. } = kind
            {
                let node = read.blocks[1].to_json();
                let words = node["content"][1]["content"].as_array().cloned();
                return Some(Said {
                    name: self.name(&speaker.name, text, true),
                    note: None,
                    attrs: json!({
                        "display_as": speaker.display_as,
                        "expression": speaker.expression,
                        "voice": speaker.voice,
                    }),
                    words: words.unwrap_or_default(),
                });
            }
        }
        let found = header_in(text, &self.around.people).filter(|found| !found.words.is_empty())?;
        Some(Said {
            name: self.name(found.name, found.words, found.clear),
            note: found.note.map(str::to_owned),
            attrs: json!({}),
            words: text_nodes(found.words, own),
        })
    }

    fn name(&mut self, written: &str, says: &str, clear: bool) -> usize {
        let wanted = folded(written);
        if let Some(at) = self
            .names
            .iter()
            .position(|name| folded(&name.written) == wanted)
        {
            self.names[at].count += 1;
            self.names[at].likely |= clear;
            return at;
        }
        self.names.push(Name {
            written: written.to_owned(),
            who: matching(&self.around.people, written),
            count: 1,
            likely: clear,
            says: says.to_owned(),
        });
        self.names.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cast() -> Around {
        let person = |id: &str, names: &[&str]| Person {
            id: id.to_owned(),
            names: names.iter().map(|&name| name.to_owned()).collect(),
        };
        Around {
            people: vec![
                person("rin", &["rin", "Rin", "凛", "R"]),
                person("rei", &["rei", "Rei", "R"]),
            ],
            ..Around::default()
        }
    }

    /// Who says what, by the name that is written; nobody for prose.
    fn told(text: &str, each: Option<bool>) -> Vec<(String, String)> {
        let read = read(text, each, &cast());
        let words = |nodes: &[Value]| {
            let words = nodes.iter().map(|node| match node["type"].as_str() {
                Some("tag") => node["attrs"]["source"].as_str().unwrap_or_default(),
                _ => node["text"].as_str().unwrap_or_default(),
            });
            words.collect::<String>()
        };
        read.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Node(node) => (
                    node["type"].as_str().unwrap_or_default().to_owned(),
                    node["attrs"]["source"]
                        .as_str()
                        .or(node["attrs"]["label"].as_str())
                        .map_or_else(
                            || words(node["content"].as_array().map_or(&[], Vec::as_slice)),
                            str::to_owned,
                        ),
                ),
                Piece::Part(part) => match &part.said {
                    Some(said) => (read.names[said.name].written.clone(), words(&said.words)),
                    None => (String::new(), words(&part.plain)),
                },
            })
            .collect()
    }

    fn pairs(told: &[(String, String)]) -> Vec<(&str, &str)> {
        let pairs = told.iter();
        pairs.map(|(who, what)| (&**who, &**what)).collect()
    }

    #[test]
    fn names_are_found_in_the_ways_they_are_written() {
        let text = "夕方。\n凛：もう閉めるの？\nRin: Not yet.\nＲｉｎ： ……\n凛「待って」\n【凛】はい。\n**Rin:** Wait.\n**Rin** (smile): Go.\nRei（低声）：好。";
        assert_eq!(
            pairs(&told(text, None)),
            [
                ("", "夕方。"),
                ("凛", "もう閉めるの？"),
                ("Rin", "Not yet."),
                ("Rin", "……"),
                ("凛", "「待って」"),
                ("凛", "はい。"),
                ("Rin", "Wait."),
                ("Rin", "Go."),
                ("Rei", "好。"),
            ]
        );
        let read = read(text, None, &cast());
        let who: Vec<_> = read
            .names
            .iter()
            .map(|name| (&*name.written, &name.who[..]))
            .collect();
        let rin = ["rin".to_owned()];
        assert_eq!(
            who,
            [
                ("凛", &rin[..]),
                ("Rin", &rin[..]),
                ("Rei", &["rei".to_owned()][..])
            ]
        );
        let notes = read.pieces.iter().filter_map(|piece| match piece {
            Piece::Part(part) => part.said.as_ref(),
            Piece::Node(_) => None,
        });
        let notes: Vec<_> = notes.collect();
        assert_eq!(notes[6].attrs["expression"], "smile");
        assert_eq!(notes[7].note.as_deref(), Some("低声"));
    }

    #[test]
    fn a_colon_in_a_sentence_is_no_name() {
        for prose in [
            "The clock said 12:30.",
            "See https://example.com",
            "There were three of them left: Rin, Rei and the cat.",
            "12:30",
            "彼は「はい」と言った。",
            "彼は「はい」",
            "He said \"no\"",
            "Rinse:clean",
        ] {
            assert_eq!(pairs(&told(prose, None)), [("", prose)], "{prose}");
        }
        // One may be a name, and says so: whoever pastes it decides.
        let read = read(
            "Note: bring a lamp.\n\nR: Who?\n\nKai: I.\n\nKai: Me.",
            None,
            &cast(),
        );
        let names: Vec<_> = read
            .names
            .iter()
            .map(|name| (&*name.written, name.who.len(), name.likely))
            .collect();
        assert_eq!(
            names,
            [("Note", 0, false), ("R", 2, false), ("Kai", 0, true)]
        );
        let Piece::Part(part) = &read.pieces[0] else {
            panic!("a paragraph")
        };
        assert_eq!(
            part.plain,
            [json!({ "type": "text", "text": "Note: bring a lamp." })]
        );
    }

    #[test]
    fn lines_that_a_page_broke_are_one_paragraph() {
        let page = "It had rained since the morning, and the hill was\nempty but for the lamp that somebody had left on\nthe wall.\n\nRin: Is it\nyours?";
        assert_eq!(
            pairs(&told(page, None)),
            [
                (
                    "",
                    "It had rained since the morning, and the hill was empty but for the lamp that somebody had left on the wall."
                ),
                ("Rin", "Is it yours?"),
            ]
        );
        assert_eq!(told(page, Some(true)).len(), 5);
        assert_eq!(
            pairs(&told("雨が\n降る。", Some(false))),
            [("", "雨が降る。")]
        );
        // A name on a line of its own is of the one below it.
        assert_eq!(
            pairs(&told("凛：\n待って。\n雨。", None)),
            [("凛", "待って。"), ("", "雨。")]
        );
    }

    #[test]
    fn script_among_it_stays_script() {
        let text = "@bg hill\nRin: Look. {w=0.5}There.\n\n@sparkle on=rin\n\n@if trust.rin >= 2\nRin: You.\n@endif\n\n@choice\n- Go -> @jump #start\n- Stay: here -> @jump #b\n\n## start | Start\nIt {is a {brace.\n\n@if broken\nRin: Lost.";
        let around = Around {
            labels: ["start".to_owned()].into(),
            ..cast()
        };
        let read = read(text, None, &around);
        assert_eq!(read.taken, ["start"]);
        let told = told(text, None);
        let told = pairs(&told);
        assert_eq!(told[0], ("directive_card", "@bg hill"));
        assert_eq!(told[1], ("Rin", "Look. {w=0.5}There."));
        assert_eq!(told[2], ("raw_block", "@sparkle on=rin"));
        assert_eq!(told[4], ("Rin", "You."));
        assert_eq!(told[5], ("directive_card", "@endif"));
        assert_eq!(told[6].0, "choice_block");
        assert_eq!(told[8], ("", "It {is a {brace."));
        assert_eq!(told[9].0, "raw_block");
        assert!(told[9].1.contains("Rin: Lost."), "{told:?}");
        // The label that was taken has another name, and what leads there too.
        let Piece::Node(choice) = &read.pieces[6] else {
            panic!("a menu")
        };
        let choice = choice.to_string();
        assert!(
            choice.contains("@jump #start_2") && choice.contains("@jump #b"),
            "{choice}"
        );
    }

    #[test]
    fn an_id_is_of_one_line_only() {
        let text = "<!-- @id a_1 -->\nOne.\n\n<!-- @id a_2 -->\nTwo.\n\n<!-- @id a_2 -->\nThree.";
        let around = Around {
            ids: ["a_1".to_owned()].into(),
            ..cast()
        };
        let read = read(text, None, &around);
        let ids: Vec<_> = read
            .pieces
            .iter()
            .map(|piece| match piece {
                Piece::Part(part) => part.id.as_deref(),
                Piece::Node(_) => Some("a node"),
            })
            .collect();
        assert_eq!(ids, [None, Some("a_2"), None]);
        assert_eq!(read.taken, ["a_1", "a_2"]);
    }

    #[test]
    fn prose_is_written_as_the_words_it_is() {
        for prose in [
            "# Notes",
            "- a list",
            "---",
            "a * b {c}",
            "@ noon",
            "1. One",
            "\\",
        ] {
            let read = read(prose, None, &cast());
            let Piece::Part(part) = &read.pieces[0] else {
                panic!("{prose}: no paragraph")
            };
            let doc = json!({ "type": "doc", "content": [{ "type": "narration_block", "content": part.plain }] });
            let doc = Doc::from_json(&doc).expect("a document");
            let written = doc.merge("## a\n", &Shorthands::default()).text;
            let again = Doc::read(&written, &Shorthands::default()).doc;
            assert_eq!(
                again.blocks.last().map(|block| &block.kind),
                Some(&doc.blocks[0].kind),
                "{written}"
            );
        }
    }
}
