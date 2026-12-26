//! Where the story reads and changes a variable, another name for one, and
//! whether a condition holds.

use std::collections::BTreeMap;

use kuroko_project::{Manifest, Project, Theme};
use kuroko_script::{Value, expr::evaluate, parse_expr};
use kuroko_tools::change;
use serde::Serialize;
use serde_json::{Value as Json, json};

use crate::workspace::Workspace;

const MANIFEST: &str = "kuroko.json";
const THEME: &str = "theme.json";
const PERSISTENT: &str = "persistent.";

/// Everything that has to do with a variable.
#[derive(Debug, Serialize)]
pub(crate) struct VariableUses {
    /// The lines of the scenes.
    pub(crate) places: Vec<VariableUse>,
    /// The other files that name it: translations, the look, the gallery.
    files: Vec<String>,
    /// The game has screens of its own, which may read it without saying so.
    unsure: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct VariableUse {
    pub(crate) file: String,
    /// Counted from 0.
    pub(crate) line: u32,
    /// What the line says.
    words: String,
    /// The line gives it a value, and does not only read it.
    writes: bool,
    /// Its name can be told there from the other words of the line.
    clear: bool,
}

/// What a line does with a variable, and the line with another name for it.
struct Told {
    line: String,
    found: usize,
    writes: bool,
}

/// Every place that has to do with the variable `path`.
pub(crate) fn of(workspace: &Workspace, path: &str) -> VariableUses {
    let project = workspace.project();
    let places = workspace.report().variables.get(path);
    let places = places.into_iter().flatten().map(|place| {
        let line = workspace
            .text(&place.file)
            .and_then(|text| text.lines().nth(place.line as usize - 1))
            .unwrap_or_default();
        let told = told(line, path, path);
        VariableUse {
            file: place.file.clone(),
            line: place.line.saturating_sub(1),
            words: line.trim().to_owned(),
            writes: told.writes,
            clear: told.found > 0,
        }
    });
    VariableUses {
        places: places.collect(),
        files: elsewhere(workspace, path, path)
            .map(|texts| texts.into_keys().collect())
            .unwrap_or_default(),
        unsure: project.has_custom_ui(),
    }
}

/// Gives the variable `from` the name `to`, wherever it is clear that it is
/// meant, and `declared` as what it is. The lines that still have the old name.
pub(crate) fn rename(
    workspace: &mut Workspace,
    from: &str,
    to: &str,
    declared: &Json,
) -> Result<Vec<VariableUse>, String> {
    let manifest = &workspace.project().manifest;
    if manifest.variable_type(from).is_none() {
        return Err(format!("the story has no variable `{from}`"));
    }
    if from != to && manifest.variable_type(to).is_some() {
        return Err(format!("there is a `{to}` already"));
    }
    let places = of(workspace, from).places;
    let (clear, left): (Vec<_>, Vec<_>) = places.into_iter().partition(|place| place.clear);
    let mut texts = elsewhere(workspace, from, to)?;

    let mut scenes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for place in &clear {
        let text = workspace.text(&place.file).unwrap_or_default();
        let lines = scenes
            .entry(&place.file)
            .or_insert_with(|| text.split_inclusive('\n').map(str::to_owned).collect());
        let line = &mut lines[place.line as usize];
        *line = told(line, from, to).line;
    }
    let scenes = scenes.into_iter();
    texts.extend(scenes.map(|(file, lines)| (file.to_owned(), lines.concat())));

    // What it is stands in the manifest, which may name it in other places too.
    let text = match texts.remove(MANIFEST) {
        Some(text) => text,
        None => workspace.text(MANIFEST).unwrap_or_default().to_owned(),
    };
    let text = change::manifest(&text, &place_of(to), Some(declared))?;
    let text = match from == to {
        true => text,
        false => change::manifest(&text, &place_of(from), None)?,
    };
    texts.insert(MANIFEST.to_owned(), text);
    for (file, text) in &texts {
        workspace
            .put(file, text)
            .map_err(|error| error.to_string())?;
    }
    if from == to {
        return Ok(Vec::new());
    }

    // Every line that was changed is about the new one now.
    let now = of(workspace, to).places;
    let kept = |place: &&VariableUse| {
        now.iter()
            .any(|now| (&now.file, now.line) == (&place.file, place.line))
    };
    match clear.iter().find(|place| !kept(place)) {
        Some(place) => Err(format!(
            "{}:{} would not find it by the new name",
            place.file,
            place.line + 1
        )),
        None => Ok(left),
    }
}

/// Takes the variable `path` out of the manifest.
pub(crate) fn remove(workspace: &mut Workspace, path: &str) -> Result<(), String> {
    if workspace.project().manifest.variable_type(path).is_none() {
        return Err(format!("the story has no variable `{path}`"));
    }
    let text = workspace.text(MANIFEST).unwrap_or_default();
    let text = change::manifest(text, &place_of(path), None)?;
    let put = workspace.put(MANIFEST, &text);
    put.map_err(|error| error.to_string())
}

/// Where the manifest declares a variable.
fn place_of(path: &str) -> [&str; 2] {
    match path.strip_prefix(PERSISTENT) {
        Some(name) => ["persistent_variables", name],
        None => ["variables", path],
    }
}

/// The files besides the scenes that name `from`, with `to` in its place.
fn elsewhere(
    workspace: &Workspace,
    from: &str,
    to: &str,
) -> Result<BTreeMap<String, String>, String> {
    let mut texts = BTreeMap::new();
    let locales = workspace
        .text_files()
        .filter(|file| file.starts_with("locales/") && file.ends_with(".json"));
    for file in locales {
        let text = workspace.text(file).unwrap_or_default();
        let mut found = 0;
        let lines = text.split_inclusive('\n').map(|line| {
            let told = shown(line, from, to);
            found += told.found;
            told.line
        });
        let new: String = lines.collect();
        if found > 0 {
            texts.insert(file.to_owned(), new);
        }
    }

    let theme = workspace.text(THEME).unwrap_or_default();
    if let Ok(read) = serde_json::from_str::<Theme>(theme) {
        let mut items = read.hud.items;
        let mut found = false;
        for item in &mut items {
            if let Some(new) = in_expr(&item.expr, from, to) {
                item.expr = new;
                found = true;
            }
        }
        if found {
            let new = change::theme(theme, &["hud", "items"], Some(&json!(items)))?;
            texts.insert(THEME.to_owned(), new);
        }
    }

    let manifest = workspace.text(MANIFEST).unwrap_or_default();
    if let Ok(mut read) = serde_json::from_str::<Manifest>(manifest) {
        let mut found = false;
        for replay in &mut read.replays {
            if let Some(value) = replay.variables.remove(from) {
                replay.variables.insert(to.to_owned(), value);
                found = true;
            }
        }
        if found {
            let new = change::manifest(manifest, &["replays"], Some(&json!(read.replays)))?;
            texts.insert(MANIFEST.to_owned(), new);
        }
    }
    Ok(texts)
}

/// An expression with another name for a variable; `None` where it has none.
fn in_expr(source: &str, from: &str, to: &str) -> Option<String> {
    let expr = parse_expr(source, 0).ok()?;
    let mut places = Vec::new();
    expr.visit_vars(&mut |path, span| {
        if path == from {
            places.push(span);
        }
    });
    places.sort_by_key(|span| span.start);
    let mut new = source.to_owned();
    for span in places.iter().rev() {
        new.replace_range(span.start..span.end, to);
    }
    (!places.is_empty()).then_some(new)
}

const fn is_part(c: char) -> bool {
    c == '_' || c == '.'
}

/// Whether `name` stands at `at` by itself, and not as part of another one.
fn stands(line: &str, at: usize, name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || is_part(c);
    let after = &line[at..];
    let mut next = after.strip_prefix(name).unwrap_or(".x").chars();
    let ends = match next.next() {
        // A name ends before the dot of a sentence.
        Some('.') => !next.next().is_some_and(char::is_alphabetic),
        Some(c) => !part(c),
        None => true,
    };
    ends && !line[..at].ends_with(part) && !line[..at].ends_with('#')
}

/// A text with another name where it shows the variable: `{{name}}`.
fn shown(line: &str, from: &str, to: &str) -> Told {
    let mut new = String::new();
    let mut found = 0;
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("{{") {
        let Some((name, after)) = after.split_once("}}") else {
            break;
        };
        let is = name.trim() == from;
        found += usize::from(is);
        new = new + before + "{{" + if is { to } else { name } + "}}";
        rest = after;
    }
    new.push_str(rest);
    Told {
        line: new,
        found,
        writes: false,
    }
}

/// A line of a scene with another name for a variable, wherever nothing else
/// can be meant by it.
fn told(line: &str, from: &str, to: &str) -> Told {
    let shown = shown(line, from, to);
    let (line, mut found, mut writes) = (&*shown.line, shown.found, false);
    let start = line.len() - line.trim_start().len();
    let option = line[start..].starts_with("- ");
    let mut new = String::new();
    let mut copied = 0;
    let (mut quoted, mut braces) = (false, 0_usize);
    // The directive that is being read, where its words begin, and how deep in
    // brackets it is.
    let mut directive: Option<(&str, usize)> = None;
    let mut deep = 0_usize;
    let mut condition = false;
    // An option does something after its arrow.
    let mut acts = line[start..].starts_with('@');
    for (at, c) in line.char_indices() {
        if at < copied {
            continue;
        }
        let rest = &line[at..];
        match c {
            '"' => quoted = !quoted,
            _ if quoted => continue,
            '{' if rest.starts_with("{{") => braces += 1,
            '}' if rest.starts_with("}}") => braces = braces.saturating_sub(1),
            '[' if option && !acts => {
                condition = rest.starts_with("[if:") || rest.starts_with("[disabled_if:");
            }
            ']' if condition && !acts => condition = false,
            '(' => deep += 1,
            ')' => deep = deep.saturating_sub(1),
            '-' if option && !condition && rest.starts_with("->") => acts = true,
            ';' if deep == 0 => directive = None,
            '@' if acts && directive.is_none() => {
                let word = &rest[1..];
                let end = word.find(|c: char| !c.is_alphanumeric() && c != '_');
                let word = &word[..end.unwrap_or(word.len())];
                directive = Some((word, at + 1 + word.len()));
                deep = 0;
            }
            _ => {}
        }
        if braces > 0 || !rest.starts_with(from) || !stands(line, at, from) {
            continue;
        }
        let after = rest[from.len()..].trim_start();
        let called = rest[from.len()..].starts_with('(');
        let given = after.starts_with('=') && !after.starts_with("==");
        let (is, gives) = match directive {
            _ if condition => (!called, false),
            Some((word, words)) => {
                let before = line[words..at].trim();
                match word {
                    "if" | "elif" | "return" => (!called, false),
                    "set" | "random" => (!called, before.is_empty()),
                    // What is before the sign is a name of its own.
                    "local" => (!called && before.contains('='), false),
                    // The name of an argument is one of the screen's.
                    "call" if deep > 0 => (!called && !given, false),
                    "call" => (before.ends_with("->"), before.ends_with("->")),
                    _ => (false, false),
                }
            }
            None => (false, false),
        };
        if is {
            new += &line[copied..at];
            new += to;
            copied = at + from.len();
            found += 1;
            writes |= gives;
        }
    }
    new += &line[copied..];
    Told {
        line: new,
        found,
        writes,
    }
}

/// Whether a condition holds with these values, as the game would have it;
/// `None` where that cannot be told.
pub(crate) fn holds(
    project: &Project,
    condition: &str,
    values: &BTreeMap<String, Value>,
) -> Option<bool> {
    let expr = parse_expr(condition, 0).ok()?;
    let value = |path: &str| {
        let value = values.get(path)?.clone();
        match project.manifest.variable_type(path) {
            Some(declared) => value.coerce(declared),
            None => Some(value),
        }
    };
    match evaluate(&expr, &value).ok()? {
        Value::Bool(holds) => Some(holds),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::Folder;

    const GAME: &str = r#"{
  "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
  "variables": {
    "trust": { "type": "int", "default": 1 },
    "trust.rin": { "type": "int", "default": 0 },
    "ratio": { "type": "float", "default": 0.5 },
    "mood": { "type": "string", "default": "shy" }
  },
  "persistent_variables": { "trust": { "type": "int", "default": 0 } },
  "replays": [{ "title": "One", "scene": "a", "first": "start", "variables": { "trust": 2 } }]
}"#;
    const SCENE: &str = "scenes/a.scene.md";
    const LINES: &str = "## start

In trust we trust, {{trust}} times. {do: @se trust}And trust.

@bgm trust
@set trust = trust + trust.rin
@set persistent.trust = max(trust, 1)
@local trust = trust * 2
@if trust >= 2 && mood == \"trust\"
@bg hill \"trust\"
@endif

@choice
- Trust: trust {{trust}} [if: trust > 1] -> @set trust -= 1; @jump #trust
- No -> @jump #trust

## trust

@ending done
";

    fn game(name: &str) -> (Folder, Workspace) {
        let folder = Folder::new(name);
        folder.write("kuroko.json", GAME);
        folder.write(SCENE, LINES);
        folder.write(
            "theme.json",
            r#"{ "hud": { "enabled": true, "items": [{ "label": "trust", "expr": "trust + 1" }] } }"#,
        );
        folder.write(
            "locales/ja.json",
            "{ \"schema_version\": 1, \"language\": \"ja\", \"hints\": { \"trust\": \"{{trust}} / {{trust.rin}}\" } }\n",
        );
        let workspace = Workspace::open(&folder.0).expect("a game");
        (folder, workspace)
    }

    #[test]
    fn a_line_says_whether_it_reads_or_changes_a_variable() {
        let (_folder, workspace) = game("variable-uses");
        let uses = of(&workspace, "trust");
        let lines: Vec<_> = uses
            .places
            .iter()
            .map(|place| (place.line, place.writes, place.clear))
            .collect();
        assert_eq!(
            lines,
            [
                (2, false, true),
                (5, true, true),
                (6, false, true),
                (7, false, true),
                (8, false, true),
                (13, true, true),
            ]
        );
        assert_eq!(uses.files, ["kuroko.json", "locales/ja.json", "theme.json"]);
        assert!(!uses.unsure);
    }

    #[test]
    fn another_name_is_written_where_the_variable_is_meant() {
        let (folder, mut workspace) = game("variable-rename");
        let declared = json!({ "type": "int", "default": 3 });
        let left = rename(&mut workspace, "trust", "faith", &declared).expect("renamed");
        assert_eq!(left, []);
        let wanted = "## start

In trust we trust, {{faith}} times. {do: @se trust}And trust.

@bgm trust
@set faith = faith + trust.rin
@set persistent.trust = max(faith, 1)
@local trust = faith * 2
@if faith >= 2 && mood == \"trust\"
@bg hill \"trust\"
@endif

@choice
- Trust: trust {{faith}} [if: faith > 1] -> @set faith -= 1; @jump #trust
- No -> @jump #trust

## trust

@ending done
";
        assert_eq!(folder.read(SCENE), wanted);
        let manifest: Json = serde_json::from_str(&folder.read("kuroko.json")).expect("json");
        assert_eq!(manifest["variables"]["faith"], declared);
        assert!(manifest["variables"]["trust"].is_null());
        assert_eq!(manifest["persistent_variables"]["trust"]["type"], "int");
        assert_eq!(manifest["replays"][0]["variables"], json!({ "faith": 2 }));
        let theme: Json = serde_json::from_str(&folder.read("theme.json")).expect("json");
        assert_eq!(
            theme["hud"]["items"][0],
            json!({ "label": "trust", "expr": "faith + 1" })
        );
        assert!(
            folder
                .read("locales/ja.json")
                .contains("\"trust\": \"{{faith}} / {{trust.rin}}\"")
        );

        remove(&mut workspace, "ratio").expect("removed");
        assert!(!folder.read("kuroko.json").contains("ratio"));
        let taken = rename(&mut workspace, "faith", "mood", &declared);
        assert!(taken.expect_err("taken").contains("already"));
        assert!(rename(&mut workspace, "gone", "here", &declared).is_err());
    }

    #[test]
    fn a_condition_holds_as_in_the_game() {
        let (_folder, workspace) = game("variable-holds");
        let values = |trust: Json| -> BTreeMap<String, Value> {
            serde_json::from_value(json!({ "trust": trust, "ratio": 1, "mood": "shy" }))
                .expect("values")
        };
        let project = workspace.project();
        let holds = |condition: &str, trust: Json| holds(project, condition, &values(trust));
        assert_eq!(holds("trust >= 2", json!(1)), Some(false));
        assert_eq!(holds("trust >= 2", json!(2)), Some(true));
        // It is a fraction, although it is a whole one now.
        assert_eq!(holds("ratio / 2 > 0.4", json!(1)), Some(true));
        assert_eq!(holds("trust.rin > 1", json!(1)), None, "it has no value");
        assert_eq!(holds("trust", json!(1)), None, "no yes or no");
        assert_eq!(holds("trust >=", json!(1)), None);
        assert_eq!(
            holds("mood == \"shy\" || trust.rin > 1", json!(1)),
            Some(true)
        );
    }
}
