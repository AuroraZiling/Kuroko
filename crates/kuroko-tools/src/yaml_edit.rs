//! Changing one value of a YAML file and nothing else of it.
//!
//! This reads block mappings with one key per line, as people write
//! character cards. Whoever changes a file reads the result again and writes
//! the whole of it where this was not enough.

/// `text` with the entry at `path` set to `value`, as YAML writes it after
/// the colon, or taken out when it is `None`. Mappings on the way are made.
/// Lines of `value` after the first are its block, indented from 0. `None`
/// when `text` has another shape.
pub fn set(text: &str, path: &[&str], value: Option<&str>) -> Option<String> {
    let mut lines: Vec<&str> = text.lines().collect();
    let edited = edit(&mut lines, 0..usize::MAX, 0, path, value)?;
    let mut text = edited.join("\n");
    text.push('\n');
    Some(text)
}

/// `text` with another key for the entry at `path`. `None` when it has none
/// there, or has another shape.
pub fn rename(text: &str, path: &[&str], to: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (mut within, mut indent) = (0..lines.len(), 0);
    let mut found = None;
    for (i, key) in path.iter().enumerate() {
        let entries = entries(&lines, within.clone(), indent)?;
        let entry = entries.into_iter().find(|entry| entry.key == *key)?;
        found = Some((entry.lines.start, entry.rest));
        within = entry.lines.start + 1..entry.lines.end;
        if i + 1 < path.len() {
            let inner = lines[within.clone()].iter().find(|line| is_content(line));
            indent = indent_of(inner?);
        }
    }
    let (at, rest) = found?;
    let mut out: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
    out[at] = format!("{}{}:{rest}", " ".repeat(indent), key(to));
    let mut text = out.join("\n");
    text.push('\n');
    Some(text)
}

/// `text` without quotes where it is the same without them, as paths and names
/// are.
pub fn plain(text: &str) -> String {
    let fits = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '{' | '}');
    let path = text.contains('/') && text.starts_with(char::is_alphabetic);
    match path && text.chars().all(fits) {
        true => text.to_owned(),
        false => key(text),
    }
}

/// An entry of a mapping, with the lines of its value.
struct Entry {
    key: String,
    /// What follows the colon.
    rest: String,
    lines: std::ops::Range<usize>,
}

fn edit(
    lines: &mut [&str],
    within: std::ops::Range<usize>,
    indent: usize,
    path: &[&str],
    value: Option<&str>,
) -> Option<Vec<String>> {
    let within = within.start..within.end.min(lines.len());
    let (key, rest) = path.split_first()?;
    let entries = entries(lines, within.clone(), indent)?;
    let found = entries.iter().find(|entry| entry.key == *key);
    if let (Some(entry), [_, ..]) = (found, rest) {
        let plain = entry.rest.split('#').next().unwrap_or_default().trim();
        if plain.is_empty() {
            let inner = entry.lines.start + 1..entry.lines.end;
            let deeper = lines[inner.clone()]
                .iter()
                .find(|line| is_content(line))
                .map_or(indent + 2, |line| indent_of(line));
            if deeper <= indent {
                return None;
            }
            return edit(lines, inner, deeper, rest, value);
        }
        if plain != "{}" {
            return None;
        }
    }
    let mut out: Vec<String> = lines.iter().map(|line| (*line).to_owned()).collect();
    let Some(value) = value else {
        if let Some(entry) = found {
            out.drain(entry.lines.clone());
        }
        return Some(out);
    };
    let mut written = Vec::new();
    let mut depth = indent;
    for (i, key) in path.iter().enumerate() {
        let blanks = " ".repeat(depth);
        let key = self::key(key);
        if i + 1 < path.len() {
            written.push(format!("{blanks}{key}:"));
            depth += 2;
            continue;
        }
        let mut value = value.lines();
        let first = value.next().unwrap_or("\"\"");
        written.push(match first.is_empty() {
            true => format!("{blanks}{key}:"),
            false => format!("{blanks}{key}: {first}"),
        });
        written.extend(value.map(|line| match line.is_empty() {
            true => String::new(),
            false => format!("{blanks}  {line}"),
        }));
    }
    match found {
        Some(entry) => {
            out.splice(entry.lines.clone(), written);
        }
        None => {
            // After the last line with content, before blank lines and comments.
            let end = entries.last().map_or(within.start, |entry| entry.lines.end);
            out.splice(end..end, written);
        }
    }
    Some(out)
}

/// The entries of the mapping in `within` whose keys are `indent` deep.
fn entries(lines: &[&str], within: std::ops::Range<usize>, indent: usize) -> Option<Vec<Entry>> {
    let mut entries: Vec<Entry> = Vec::new();
    for at in within.clone() {
        let line = lines[at];
        if !is_content(line) {
            // A comment as deep as a value may be a line of its block.
            if let Some(entry) = entries.last_mut()
                && !line.trim().is_empty()
                && indent_of(line) > indent
            {
                entry.lines.end = at + 1;
            }
            continue;
        }
        let depth = indent_of(line);
        if depth > indent || (depth == indent && line.trim_start().starts_with("- ")) {
            entries.last_mut()?.lines.end = at + 1;
            continue;
        }
        if depth < indent {
            return None;
        }
        let (key, rest) = split_key(line.trim_start())?;
        entries.push(Entry {
            key,
            rest: rest.to_owned(),
            lines: at..at + 1,
        });
    }
    Some(entries)
}

fn is_content(line: &str) -> bool {
    let line = line.trim_start();
    !line.is_empty() && !line.starts_with('#')
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

fn split_key(line: &str) -> Option<(String, &str)> {
    for quote in ['"', '\''] {
        if let Some(rest) = line.strip_prefix(quote) {
            let (key, rest) = rest.split_once(quote)?;
            return Some((key.to_owned(), rest.trim_start().strip_prefix(':')?));
        }
    }
    let (at, _) = line
        .match_indices(':')
        .find(|(at, _)| line[at + 1..].is_empty() || line[at + 1..].starts_with(' '))?;
    Some((line[..at].trim_end().to_owned(), &line[at + 1..]))
}

fn key(key: &str) -> String {
    let plain = key
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
        && !key.is_empty()
        && key.parse::<f64>().is_err()
        && !["true", "false", "null", "yes", "no", "on", "off", "y", "n"]
            .contains(&key.to_lowercase().as_str())
        && !key.starts_with('-');
    if plain { key.to_owned() } else { string(key) }
}

/// `text` as a YAML string: in quotes, and one of several lines as a block.
pub fn string(text: &str) -> String {
    let block = text.trim_end().contains('\n')
        && !text.starts_with([' ', '\n', '\t'])
        && text.lines().all(|line| line.trim_end() == line)
        && !text.contains(['\r', '\t']);
    if block {
        return format!("|\n{}", text.trim_end());
    }
    // A JSON string is a YAML one.
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARD: &str = r##"# Rin's card
id: rin
name: Rin   # as in the script
aliases: ["Rin"]
theme_color: "#f472b6"
profile: |
  Says what she
  thinks.

  # not a comment
expressions:
  normal:
    placeholder: "Work apron"

  # to be drawn
  smile:
    placeholder: "Small smile"
  "on": assets/chars/rin/on.png

# the end
"##;

    #[test]
    fn a_value_is_changed_in_its_place() {
        assert_eq!(
            set(CARD, &["theme_color"], Some("\"#fff\"")).expect("a card"),
            CARD.replace("#f472b6", "#fff")
        );
        assert_eq!(
            set(CARD, &["expressions", "smile"], Some("assets/a.png")).expect("a card"),
            CARD.replace(
                "  smile:\n    placeholder: \"Small smile\"",
                "  smile: assets/a.png"
            )
        );
        let edited = set(CARD, &["profile"], Some(&string("One.\n\nTwo."))).expect("a card");
        assert!(
            edited.contains("profile: |\n  One.\n\n  Two.\nexpressions:"),
            "{edited}"
        );
    }

    #[test]
    fn new_entries_follow_the_others() {
        let edited = set(CARD, &["voice_gain"], Some("0.8")).expect("a card");
        assert!(
            edited.contains("on.png\nvoice_gain: 0.8\n\n# the end"),
            "{edited}"
        );
        let edited =
            set(CARD, &["expressions", "sad"], Some("\nplaceholder: \"x\"")).expect("a card");
        assert!(
            edited.contains("on.png\n  sad:\n    placeholder: \"x\"\n"),
            "{edited}"
        );
        assert_eq!(
            set("id: a\nexpressions: {}\n", &["expressions", "b"], Some("c")).expect("a card"),
            "id: a\nexpressions:\n  b: c\n"
        );
        assert_eq!(
            set("id: a\n", &["expressions", "b"], Some("c")).expect("a card"),
            "id: a\nexpressions:\n  b: c\n"
        );
    }

    #[test]
    fn entries_are_taken_out() {
        let edited = set(CARD, &["expressions", "on"], None).expect("a card");
        assert_eq!(
            edited,
            CARD.replace("  \"on\": assets/chars/rin/on.png\n", "")
        );
        assert_eq!(set(CARD, &["missing"], None).expect("a card"), CARD);
    }

    #[test]
    fn flow_mappings_are_refused() {
        assert_eq!(set("a: { b: 1 }\n", &["a", "b"], Some("2")), None);
    }
}
