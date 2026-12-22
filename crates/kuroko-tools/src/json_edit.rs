//! Changing one value of a JSON file and nothing else of it.

use serde_json::Value;

/// A value in a text.
#[derive(Debug, Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
}

/// A member of an object.
struct Member {
    key: String,
    start: usize,
    value: Span,
}

/// `text` with the value at `path` set, or taken out when `value` is `None`.
/// Objects on the way are made. `None` when `text` has another shape, or is
/// not JSON.
pub fn set(text: &str, path: &[&str], value: Option<&Value>) -> Option<String> {
    serde_json::from_str::<Value>(text).ok()?;
    let root = Span {
        start: text.len() - text.trim_start().len(),
        end: text.trim_end().len(),
    };
    let edited = edit(text, root, path, value)?;
    serde_json::from_str::<Value>(&edited).ok()?;
    Some(edited)
}

fn edit(text: &str, object: Span, path: &[&str], value: Option<&Value>) -> Option<String> {
    let (key, rest) = path.split_first()?;
    let members = members(text, object)?;
    let found = members.iter().position(|member| member.key == *key);
    if let (Some(at), [_, ..]) = (found, rest) {
        return edit(text, members[at].value, rest, value);
    }
    let Some(value) = value else {
        return Some(found.map_or_else(|| text.to_owned(), |at| remove(text, &members, at)));
    };
    // What is missing on the way is made around the value.
    let nested = rest.iter().rev().fold(value.clone(), |value, key| {
        Value::Object([((*key).to_owned(), value)].into_iter().collect())
    });
    let indent = members.first().map_or_else(
        || format!("{}  ", indent_at(text, object.start)),
        |member| indent_at(text, member.start).to_owned(),
    );
    let written = write(&nested, &indent);
    if let Some(at) = found {
        let Span { start, end } = members[at].value;
        return Some(format!("{}{written}{}", &text[..start], &text[end..]));
    }
    let member = format!("{}: {written}", Value::from(*key));
    let Some(last) = members.last() else {
        let outer = indent_at(text, object.start);
        let (before, after) = (&text[..object.start], &text[object.end..]);
        return Some(format!("{before}{{\n{indent}{member}\n{outer}}}{after}"));
    };
    // In a line of its own where the others are.
    let between = match text[object.start..members[0].start].contains('\n') {
        true => format!(",\n{indent}"),
        false => ", ".to_owned(),
    };
    let end = last.value.end;
    Some(format!("{}{between}{member}{}", &text[..end], &text[end..]))
}

fn remove(text: &str, members: &[Member], at: usize) -> String {
    let end = members[at].value.end;
    let (start, end) = match (at.checked_sub(1), members.get(at + 1)) {
        (_, Some(next)) => (members[at].start, next.start),
        (Some(before), None) => (members[before].value.end, end),
        (None, None) => (members[at].start, end),
    };
    format!("{}{}", &text[..start], &text[end..])
}

/// The blanks the line of `offset` starts with.
fn indent_at(text: &str, offset: usize) -> &str {
    let start = text[..offset].rfind('\n').map_or(0, |newline| newline + 1);
    let line = &text[start..];
    &line[..line.len() - line.trim_start_matches([' ', '\t']).len()]
}

/// `value` in one line while it is short, else in several.
fn write(value: &Value, indent: &str) -> String {
    const WIDTH: usize = 90;
    let short = in_line(value);
    match value {
        Value::Array(items) if short.len() > WIDTH && !items.is_empty() => {
            let inner = format!("{indent}  ");
            let items: Vec<_> = items
                .iter()
                .map(|item| format!("{inner}{}", write(item, &inner)))
                .collect();
            format!("[\n{}\n{indent}]", items.join(",\n"))
        }
        Value::Object(members) if short.len() > WIDTH && !members.is_empty() => {
            let inner = format!("{indent}  ");
            let members: Vec<_> = members
                .iter()
                .map(|(key, item)| {
                    let key = Value::from(key.as_str());
                    format!("{inner}{key}: {}", write(item, &inner))
                })
                .collect();
            format!("{{\n{}\n{indent}}}", members.join(",\n"))
        }
        _ => short,
    }
}

fn in_line(value: &Value) -> String {
    match value {
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(in_line).collect();
            format!("[{}]", items.join(", "))
        }
        Value::Object(members) if members.is_empty() => "{}".to_owned(),
        Value::Object(members) => {
            let members: Vec<_> = members
                .iter()
                .map(|(key, item)| format!("{}: {}", Value::from(key.as_str()), in_line(item)))
                .collect();
            format!("{{ {} }}", members.join(", "))
        }
        _ => value.to_string(),
    }
}

/// The members of the object at `span` of a valid JSON text.
fn members(text: &str, span: Span) -> Option<Vec<Member>> {
    let mut at = span.start;
    if !text[at..].starts_with('{') {
        return None;
    }
    at += 1;
    let mut members = Vec::new();
    loop {
        at = skip_blanks(text, at);
        match text.as_bytes().get(at)? {
            b'}' => return Some(members),
            b',' => at += 1,
            _ => {
                let start = at;
                at = end_of(text, at)?;
                let key = serde_json::from_str(&text[start..at]).ok()?;
                at = skip_blanks(text, at);
                at = skip_blanks(text, at + 1);
                let end = end_of(text, at)?;
                members.push(Member {
                    key,
                    start,
                    value: Span { start: at, end },
                });
                at = end;
            }
        }
    }
}

fn skip_blanks(text: &str, at: usize) -> usize {
    text.len() - text[at..].trim_start_matches([' ', '\t', '\r', '\n']).len()
}

/// Where the value that starts at `at` ends.
fn end_of(text: &str, at: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, byte) in text[at..].bytes().enumerate() {
        let end = at + offset;
        if in_string {
            match byte {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => {
                    in_string = false;
                    if depth == 0 {
                        return Some(end + 1);
                    }
                }
                _ => {}
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' | b'[' => depth += 1,
            b'}' | b']' if depth == 0 => return Some(end),
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(end + 1);
                }
            }
            b',' | b' ' | b'\t' | b'\r' | b'\n' if depth == 0 => return Some(end),
            _ => {}
        }
    }
    Some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &str = r##"{
  "preset": "glass-light",
  "tokens": {
    "accent": "#f59e0b",
    "odd": "a } \" ,"
  },
  "vars": { "a": { "type": "int", "default": 0 } },
  "none": {}
}
"##;

    #[test]
    fn a_value_is_changed_in_its_place() {
        let edited = set(TEXT, &["tokens", "accent"], Some(&json!("#fff"))).expect("JSON");
        assert_eq!(edited, TEXT.replace("#f59e0b", "#fff"));
        let edited = set(TEXT, &["vars", "a", "default"], Some(&json!(3))).expect("JSON");
        assert_eq!(edited, TEXT.replace("\"default\": 0", "\"default\": 3"));
    }

    #[test]
    fn new_values_look_like_their_neighbors() {
        let edited = set(TEXT, &["tokens", "radius_px"], Some(&json!(4))).expect("JSON");
        let old = "\"odd\": \"a } \\\" ,\"";
        assert_eq!(
            edited,
            TEXT.replace(old, &format!("{old},\n    \"radius_px\": 4"))
        );
        let edited = set(TEXT, &["vars", "b"], Some(&json!({ "type": "bool" }))).expect("JSON");
        assert!(edited.contains("\"default\": 0 }, \"b\": { \"type\": \"bool\" } }"));
        let edited = set(TEXT, &["none", "x", "y"], Some(&json!(1))).expect("JSON");
        assert!(
            edited.contains("\"none\": {\n    \"x\": { \"y\": 1 }\n  }"),
            "{edited}"
        );
        assert_eq!(
            set("{}", &["a"], Some(&json!(true))).expect("JSON"),
            "{\n  \"a\": true\n}"
        );
    }

    #[test]
    fn a_value_is_taken_out() {
        let edited = set(TEXT, &["preset"], None).expect("JSON");
        assert_eq!(edited, TEXT.replace("\"preset\": \"glass-light\",\n  ", ""));
        let edited = set(TEXT, &["none"], None).expect("JSON");
        assert_eq!(edited, TEXT.replace(",\n  \"none\": {}", ""));
        assert_eq!(set(TEXT, &["missing", "x"], None).expect("JSON"), TEXT);
    }

    #[test]
    fn what_has_no_place_is_refused() {
        assert_eq!(set(TEXT, &["preset", "x"], Some(&json!(1))), None);
        assert_eq!(set("{ nope", &["x"], Some(&json!(1))), None);
    }
}
