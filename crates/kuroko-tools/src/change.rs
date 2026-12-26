//! Changing single values of characters, the manifest and the theme, and the
//! texts new files start with.

use kuroko_project::{Character, Keyframes, Manifest, Theme, record_values};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{json_edit, yaml_edit};

/// The keys of a character's card, in the order they are written.
const CARD: [&str; 20] = [
    "id",
    "name",
    "aliases",
    "theme_color",
    "voice_gain",
    "facing",
    "anchor",
    "default_scale",
    "profile",
    "outfits",
    "poses",
    "face",
    "mouth",
    "blink",
    "bubble_anchor",
    "voiced",
    "model",
    "psd",
    "layers",
    "expressions",
];

/// The card in `text` with the value at `path` set, or taken out. What else
/// the file says, comments included, stays as it is.
pub fn character(text: &str, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    let problem = |problem: kuroko_script::Diagnostic| problem.message;
    let now = Character::parse("", text).map_err(problem)?;
    let mut wanted = serde_json::to_value(&now).map_err(|error| error.to_string())?;
    set_at(&mut wanted, path, value);
    let expected: Character =
        serde_json::from_value(wanted.clone()).map_err(|error| error.to_string())?;
    let written = value.map(|value| written(path.last().unwrap_or(&""), value));
    let edited = yaml_edit::set(text, path, written.as_deref());
    let edited = edited.filter(|text| Character::parse("", text).as_ref() == Ok(&expected));
    // A file written in another style is written anew.
    Ok(edited.unwrap_or_else(|| write_card(&wanted)))
}

/// The card in `text` with another name for an expression, in its place.
pub fn rename_expression(text: &str, from: &str, to: &str) -> Result<String, String> {
    let now = Character::parse("", text).map_err(|problem| problem.message)?;
    let mut wanted = now;
    if let Some(source) = wanted.expressions.remove(from) {
        wanted.expressions.insert(to.to_owned(), source);
    }
    let edited = yaml_edit::rename(text, &["expressions", from], to);
    let edited = edited.filter(|text| Character::parse("", text).as_ref() == Ok(&wanted));
    match edited {
        Some(text) => Ok(text),
        None => {
            let wanted = serde_json::to_value(&wanted).map_err(|error| error.to_string())?;
            Ok(write_card(&wanted))
        }
    }
}

/// The card of a character who was drawn elsewhere, with the `values` at their
/// paths.
pub fn drawn_character(id: &str, name: &str, values: &[(Vec<&str>, Value)]) -> String {
    // Somebody gives them their own.
    const COLORS: [&str; 6] = [
        "#f472b6", "#60a5fa", "#34d399", "#fbbf24", "#a78bfa", "#fb7185",
    ];
    let sum: usize = id.bytes().map(usize::from).sum();
    let mut card = serde_json::json!({
        "id": id,
        "name": name.trim(),
        "theme_color": COLORS[sum % COLORS.len()],
        "expressions": {},
    });
    for (path, value) in values {
        set_at(&mut card, path, Some(value));
    }
    write_card(&card)
}

fn set_at(value: &mut Value, path: &[&str], new: Option<&Value>) {
    let Some((key, rest)) = path.split_first() else {
        return;
    };
    if !value.is_object() {
        *value = Value::Object(Map::new());
    }
    let Some(object) = value.as_object_mut() else {
        return;
    };
    match (rest, new) {
        ([], Some(new)) => {
            object.insert((*key).to_owned(), new.clone());
        }
        ([], None) => {
            object.remove(*key);
        }
        (rest, _) => set_at(object.entry(*key).or_insert(Value::Null), rest, new),
    }
}

fn write_card(card: &Value) -> String {
    let keys = CARD.iter().filter_map(|key| Some((*key, card.get(key)?)));
    keys.filter(|(key, value)| {
        let empty = value.as_str().is_some_and(str::is_empty)
            || value.as_array().is_some_and(Vec::is_empty);
        !(empty && matches!(*key, "aliases" | "profile"))
    })
    .fold(String::new(), |text, (key, value)| {
        yaml_edit::set(&text, &[key], Some(&written(key, value))).unwrap_or(text)
    })
}

/// `value` as YAML after the colon of `key`. Layers are a line for each.
fn written(key: &str, value: &Value) -> String {
    let Some(items) = value.as_array().filter(|_| key == "layers") else {
        return yaml(value);
    };
    let plain = |value: &Value| match value.as_str() {
        Some(text) => yaml_edit::plain(text),
        None => value.to_string(),
    };
    let one_of = |value: &Value| match value.as_array() {
        Some(names) => {
            let names: Vec<_> = names.iter().map(plain).collect();
            format!("[{}]", names.join(", "))
        }
        None => plain(value),
    };
    let mut lines = String::new();
    for item in items {
        let Some(layer) = item.as_object() else {
            lines += &format!("\n- {}", plain(item));
            continue;
        };
        let image = layer.get("image").map(plain).unwrap_or_default();
        lines += &format!("\n- image: {image}");
        if let Some(offset) = layer.get("offset").filter(|offset| !offset.is_null()) {
            lines += &format!("\n  offset: {}", yaml(offset));
        }
        let when = layer.get("when").and_then(Value::as_object);
        if let Some(when) = when.filter(|when| !when.is_empty()) {
            let when = when.iter();
            let when: Vec<_> = when
                .map(|(key, value)| format!("{key}: {}", one_of(value)))
                .collect();
            lines += &format!("\n  when: {{ {} }}", when.join(", "));
        }
    }
    match lines.is_empty() {
        true => "[]".to_owned(),
        false => lines,
    }
}

/// `value` as YAML after a colon.
fn yaml(value: &Value) -> String {
    match value {
        Value::String(text) => yaml_edit::string(text),
        // Nothing stands after the colon.
        Value::Null => "\n".to_owned(),
        Value::Object(members) if !members.is_empty() => {
            members
                .iter()
                .fold(String::new(), |text, (key, value)| {
                    // From empty text there is nothing to refuse.
                    yaml_edit::set(&text, &[key], Some(&written(key, value))).unwrap_or(text)
                })
                .lines()
                .fold(String::new(), |text, line| format!("{text}\n{line}"))
        }
        // Lists in one line are JSON's.
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(Value::to_string).collect();
            format!("[{}]", items.join(", "))
        }
        _ => value.to_string(),
    }
}

/// The record in `text` with the value at `path` set, or taken out. What else
/// the file says, comments included, stays as it is.
pub fn record(text: &str, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    let read = |text: &str| record_values(text).map_err(|problem| problem.message);
    let mut wanted = read(text)?;
    if let [key] = path {
        match value {
            Some(value) => _ = wanted.insert((*key).to_owned(), value.clone()),
            None => _ = wanted.shift_remove(*key),
        }
    }
    let written = value.map(record_value);
    let edited = yaml_edit::set(text, path, written.as_deref());
    let edited = edited.filter(|text| read(text).is_ok_and(|now| now == wanted));
    // A file written in another style is written anew.
    Ok(edited.unwrap_or_else(|| new_record(wanted.iter())))
}

/// The file of a record that says `values`, in their order.
pub fn new_record<'a>(values: impl Iterator<Item = (&'a String, &'a Value)>) -> String {
    values.fold(String::new(), |text, (key, value)| {
        yaml_edit::set(&text, &[key], Some(&record_value(value))).unwrap_or(text)
    })
}

/// Ids and the names of files stand without quotes, as people write them.
fn record_value(value: &Value) -> String {
    let word = |text: &str| !text.contains(char::is_whitespace);
    match value {
        Value::String(text) if word(text) => yaml_edit::plain(text),
        value => yaml(value),
    }
}

/// The calls in `text`, `ui/extensions.json` or a component, with the value at
/// `path` set, or taken out. Whether they still fit together is for the checks.
pub fn calls(text: &str, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    json_edit::set(text, path, value).ok_or_else(|| "the file has no place for this".to_owned())
}

/// The manifest in `text` with the value at `path` set, or taken out.
pub fn manifest(text: &str, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    json::<Manifest>(text, path, value)
}

/// The theme in `text` with the value at `path` set, or taken out.
pub fn theme(text: &str, path: &[&str], value: Option<&Value>) -> Result<String, String> {
    json::<Theme>(text, path, value)
}

fn json<T: DeserializeOwned>(
    text: &str,
    path: &[&str],
    value: Option<&Value>,
) -> Result<String, String> {
    let text = json_edit::set(text, path, value).ok_or("the file has no place for this")?;
    serde_json::from_str::<T>(&text)
        .map(|_| text)
        .map_err(|error| error.to_string())
}

/// The card of a new character.
pub fn new_character(id: &str, name: &str, color: &str) -> String {
    let quoted = |text: &str| Value::from(text).to_string();
    format!(
        "id: {id}\nname: {}\ntheme_color: {}\nfacing: right\nanchor: [0.5, 1.0]\ndefault_scale: 1.0\nprofile: \"\"\nexpressions:\n  normal:\n    placeholder: {}\n",
        quoted(name),
        quoted(color),
        quoted(&format!("{name}, a neutral look")),
    )
}

/// A new scene.
pub fn new_scene(id: &str, title: &str) -> String {
    let title = Value::from(title);
    format!("---\nid: {id}\ntitle: {title}\n---\n\n## start\n\nSomething happens here.\n")
}

/// A new page of the lorebook.
pub fn new_page(title: &str) -> String {
    format!("---\ntags: []\n---\n\n# {title}\n")
}

/// A new entry of the glossary.
pub fn new_entry(title: &str) -> String {
    format!("# {title}\n")
}

/// A new animation: a small nod, to be made into something else.
pub const NEW_ANIMATION: &str = "\
duration: 0.6s
tracks:
  y:
    - { at: 0.2s, value: 0.03 }
    - { at: 0.6s, value: 0 }
";

/// The file of an animation that is `wanted` now. What the file `text` says
/// before its first key stays, if that is comments.
pub fn animation(text: &str, wanted: &Keyframes) -> Result<String, String> {
    let head = text
        .split_inclusive('\n')
        .take_while(|line| line.trim().is_empty() || line.starts_with('#'));
    let written = head.collect::<String>() + &wanted.write();
    match Keyframes::parse("", &written) {
        Ok(_) => Ok(written),
        Err(found) => Err(found
            .into_iter()
            .map(|found| found.message)
            .collect::<Vec<_>>()
            .join("; ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_animation_keeps_what_is_said_about_it() {
        let text = format!("# Yes, please.\n\n{NEW_ANIMATION}");
        let mut nod = Keyframes::parse("", &text).unwrap();
        assert_eq!(animation(&text, &nod), Ok(text.clone()));
        nod.looped = true;
        nod.y[1].value = -0.05;
        let changed = animation(&text, &nod).unwrap();
        assert!(changed.starts_with("# Yes, please.\n\nloop: true\n"));
        assert!(changed.contains("{ at: 0.2s, value: -0.05 }"), "{changed}");
        nod.y[1].value = 9.0;
        assert!(animation(&text, &nod).unwrap_err().contains("between"));
    }

    #[test]
    fn a_card_keeps_its_comments() {
        let text =
            "# Rin\nid: rin\nname: Rin # short\nexpressions:\n  smile: { placeholder: \"x\" }\n";
        let set = |path: &[&str], value| character(text, path, Some(&value)).expect("a card");
        assert_eq!(
            set(&["name"], json!("Rin Aoki")),
            text.replace("Rin # short", "\"Rin Aoki\"")
        );
        assert!(
            set(&["aliases"], json!(["R", "Rinrin"])).ends_with("aliases: [\"R\", \"Rinrin\"]\n")
        );
        let edited = set(
            &["expressions", "sad"],
            json!({ "placeholder": "Looks away" }),
        );
        assert!(
            edited.ends_with("  sad:\n    placeholder: \"Looks away\"\n"),
            "{edited}"
        );
        let edited = set(&["expressions", "sad"], json!("assets/chars/rin/sad.png"));
        assert!(
            edited.starts_with("# Rin") && edited.contains("  sad: \"assets/"),
            "{edited}"
        );
        assert!(
            set(
                &["expressions", "y"],
                json!({ "layers": ["a.png", "b.png"] })
            )
            .contains("# Rin")
        );
        assert!(character(text, &["voice_gain"], Some(&json!("loud"))).is_err());
    }

    #[test]
    fn a_card_in_another_style_is_written_anew() {
        let text = "{ id: rin, name: Rin, expressions: { a: { placeholder: x } } }\n";
        let edited = character(text, &["expressions", "b"], Some(&json!("b.png"))).expect("a card");
        let card = Character::parse("", &edited).expect("a card");
        assert_eq!(card.expressions.len(), 2);
        assert!(
            edited.contains("\nexpressions:\n  a:\n    placeholder: \"x\"\n  b: \"b.png\"\n"),
            "{edited}"
        );
    }

    #[test]
    fn new_files_can_be_read() {
        let card =
            Character::parse("", &new_character("rin", "Rin \"R\"", "#ff0000")).expect("a card");
        assert_eq!(
            (card.name.as_str(), card.expressions.len()),
            ("Rin \"R\"", 1)
        );
        let scene = kuroko_script::parse_scene("", &new_scene("a", "A: b"));
        assert!(scene.diagnostics.is_empty());
        assert_eq!(
            scene
                .ast
                .frontmatter
                .and_then(|header| header.title)
                .as_deref(),
            Some("A: b")
        );
        assert!(theme("{}", &["tokens", "accent"], Some(&json!("#fff"))).is_ok());
        assert!(theme("{}", &["tokens", "nope"], Some(&json!("#fff"))).is_err());
    }
}
