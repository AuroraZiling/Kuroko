//! The records of the game's collections: where each is used, a new one,
//! another id for one, and the order they come in.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use kuroko_project::{
    AssetUse, CallSpec, Collection, EntryText, FieldType, Record, RecordField, UsedBy,
    is_record_name, translation_file,
};
use kuroko_tools::{change, exchange, import};
use serde::Serialize;
use serde_json::{Value as Json, json};

use crate::{calls, workspace::Workspace};

/// Every place that has to do with a record.
#[derive(Debug, Serialize)]
pub(crate) struct RecordUses {
    /// Those that name it.
    pub(crate) places: Vec<Place>,
    /// Those that can come to any of its collection: nobody can tell whether
    /// they come to this one.
    whole: Vec<Place>,
}

/// One of them.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Place {
    /// `None` where any record can be meant.
    by: Option<UsedBy>,
    pub(crate) file: String,
    /// Counted from 0.
    pub(crate) line: u32,
    /// What the line says.
    pub(crate) words: String,
}

fn collection<'a>(workspace: &'a Workspace, name: &str) -> Result<&'a Collection, String> {
    let known = workspace.project().collections.get(name);
    known.ok_or_else(|| format!("the game has no collection `{name}`"))
}

/// The record `id` of the collection `name`.
fn record<'a>(workspace: &'a Workspace, name: &str, id: &str) -> Result<&'a Record, String> {
    let known = collection(workspace, name)?.record(id);
    known.ok_or_else(|| format!("the collection `{name}` has no record `{id}`"))
}

/// Everything that comes to the record `id` of the collection `name`.
pub(crate) fn of(workspace: &Workspace, name: &str, id: &str) -> RecordUses {
    let uses = workspace.report().records.get(name);
    let place = |by, at: &AssetUse| {
        let line = at.line.saturating_sub(1);
        let text = workspace.text(&at.file).unwrap_or_default();
        Place {
            by,
            file: at.file.clone(),
            line,
            words: text
                .lines()
                .nth(line as usize)
                .unwrap_or_default()
                .trim()
                .to_owned(),
        }
    };
    let named = uses.and_then(|uses| uses.named.get(id));
    let named = named.into_iter().flatten();
    let whole = uses.into_iter().flat_map(|uses| &uses.whole);
    RecordUses {
        places: named.map(|one| place(Some(one.by), &one.at)).collect(),
        whole: whole.map(|at| place(None, at)).collect(),
    }
}

/// Sets what a record says in one of its fields, or takes that out.
pub(crate) fn set(
    workspace: &mut Workspace,
    name: &str,
    id: &str,
    field: &str,
    value: Option<&Json>,
) -> Result<(), String> {
    let spec = &collection(workspace, name)?.spec;
    let Some(known) = spec.fields.get(field) else {
        return Err(format!("the collection `{name}` has no field `{field}`"));
    };
    if value.is_none() && !known.optional {
        return Err(format!("`{id}` needs its `{field}`"));
    }
    let file = record(workspace, name, id)?.file.clone();
    let text = workspace.text(&file).unwrap_or_default();
    let text = change::record(text, &[field], value)?;
    put(workspace, &file, &text)
}

fn put(workspace: &mut Workspace, file: &str, text: &str) -> Result<(), String> {
    workspace.put(file, text).map_err(|error| error.to_string())
}

/// The file of a new record `id`.
fn file_of(name: &str, id: &str) -> String {
    format!("data/{name}/{id}.yaml")
}

/// Whether a record can be called `id`, or why it cannot.
fn free(workspace: &Workspace, name: &str, id: &str) -> Result<(), String> {
    let known = collection(workspace, name)?;
    if !is_record_name(id) {
        return Err(format!(
            "`{id}` cannot be an id: it has letters, digits, `_` and `-`"
        ));
    }
    let same = |other: &str| other.to_lowercase() == id.to_lowercase();
    if known.records.iter().any(|record| same(&record.id)) {
        return Err(format!("there is a `{id}` already"));
    }
    match workspace.has(&file_of(name, id)) {
        true => Err(format!("there is a file `{}` already", file_of(name, id))),
        false => Ok(()),
    }
}

/// An id for a new record that is called `title`.
pub(crate) fn suggest(workspace: &Workspace, name: &str, title: &str) -> String {
    let slug = import::slug(title);
    let slug = if slug.is_empty() { "new" } else { &slug };
    let numbered = (2..).map(|n| format!("{slug}_{n}"));
    std::iter::once(slug.to_owned())
        .chain(numbered)
        .find(|id| free(workspace, name, id).is_ok() || collection(workspace, name).is_err())
        .unwrap_or_default()
}

/// What a field has that nobody has filled in yet: the least it can be, and
/// for a file one that is still to be made.
fn first(name: &str, id: &str, field: &RecordField) -> Json {
    let hint = field.editor.as_ref();
    let least = hint.and_then(|hint| hint.min).unwrap_or_default();
    match field.field_type {
        FieldType::Bool => json!(false),
        #[expect(
            clippy::cast_possible_truncation,
            reason = "it is the least there can be"
        )]
        FieldType::Int => json!(least.ceil() as i64),
        FieldType::Float => json!(least),
        FieldType::List => json!([]),
        FieldType::Asset => json!(format!("{name}/{id}")),
        _ => match hint.and_then(|hint| hint.options.first()) {
            Some(option) => json!(option.value),
            None => json!(""),
        },
    }
}

/// Adds the record `id` with these values, after the others.
pub(crate) fn add(
    workspace: &mut Workspace,
    name: &str,
    id: &str,
    values: &IndexMap<String, Json>,
) -> Result<String, String> {
    free(workspace, name, id)?;
    let known = collection(workspace, name)?;
    let last = known.records.iter().filter_map(|record| record.order).max();
    let mut said = IndexMap::from([("id".to_owned(), json!(id))]);
    if let Some(last) = last {
        said.insert("order".to_owned(), json!(last + 1));
    }
    for (field, spec) in &known.spec.fields {
        let value = values.get(field).filter(|value| !value.is_null());
        match value {
            Some(value) => _ = said.insert(field.clone(), value.clone()),
            None if spec.optional => {}
            None => _ = said.insert(field.clone(), first(name, id, spec)),
        }
    }
    let file = file_of(name, id);
    let made = workspace.create(&file, &change::new_record(said.iter()));
    made.map_err(|error| error.to_string())?;
    Ok(file)
}

/// Has the records of `name` come in the order of `ids`. Those it leaves out
/// come after them.
pub(crate) fn arrange(workspace: &mut Workspace, name: &str, ids: &[String]) -> Result<(), String> {
    let known = &collection(workspace, name)?.records;
    let place = |record: &Record| ids.iter().position(|id| *id == record.id);
    let mut sorted: Vec<&Record> = known.iter().collect();
    sorted.sort_by_key(|record| place(record).unwrap_or(ids.len()));
    let numbered = sorted.into_iter().zip(1..);
    let moved = numbered.filter(|(record, order)| record.order != Some(*order));
    let moved: Vec<_> = moved
        .map(|(record, order)| (record.file.clone(), order))
        .collect();
    for (file, order) in moved {
        let text = workspace.text(&file).unwrap_or_default();
        let text = change::record(text, &["order"], Some(&json!(order)))?;
        put(workspace, &file, &text)?;
    }
    Ok(())
}

/// Takes the record `id` out of the game. What names it stays as it is.
pub(crate) fn remove(workspace: &mut Workspace, name: &str, id: &str) -> Result<(), String> {
    let file = record(workspace, name, id)?.file.clone();
    workspace.remove(&file).map_err(|error| error.to_string())
}

/// Gives the record `id` the id `to`, in its file and wherever it is named: in
/// scripts, in other records, in what its screens can answer and in the
/// translations.
pub(crate) fn rename(
    workspace: &mut Workspace,
    name: &str,
    id: &str,
    to: &str,
) -> Result<(), String> {
    let file = record(workspace, name, id)?.file.clone();
    free(workspace, name, to)?;
    let named = workspace.report().records.get(name);
    let named = named.and_then(|uses| uses.named.get(id));
    let named: Vec<AssetUse> = named
        .into_iter()
        .flatten()
        .map(|one| one.at.clone())
        .collect();

    // From the end on, so that the places before it stay where they are.
    let mut texts: BTreeMap<&str, Vec<&AssetUse>> = BTreeMap::new();
    for at in &named {
        texts.entry(&at.file).or_default().push(at);
    }
    let mut written = BTreeMap::new();
    for (file, mut places) in texts {
        places.sort_by_key(|at| (at.line, at.col));
        places.dedup();
        let text = workspace.text(file).unwrap_or_default();
        let mut lines: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
        for at in places.into_iter().rev() {
            let trouble = || format!("`{id}` cannot be told from the rest in {file}:{}", at.line);
            let line = lines.get_mut(at.line as usize - 1).ok_or_else(trouble)?;
            let start = line.char_indices().nth(at.col as usize - 1);
            let start = start.map(|(start, _)| start).ok_or_else(trouble)?;
            let quote = usize::from(line[start..].starts_with(['"', '\'']));
            let start = start + quote;
            if !line[start..].starts_with(id) {
                return Err(trouble());
            }
            line.replace_range(start..start + id.len(), to);
        }
        written.insert(file.to_owned(), lines.concat());
    }

    let own = match written.remove(&file) {
        Some(text) => text,
        None => workspace.text(&file).unwrap_or_default().to_owned(),
    };
    let own = change::record(&own, &["id"], Some(&json!(to)))?;
    for (file, text) in &written {
        put(workspace, file, text)?;
    }
    // A file that is called like its record goes on being that.
    match file.strip_suffix(&format!("/{id}.yaml")) {
        Some(folder) => {
            let new = workspace.create(&format!("{folder}/{to}.yaml"), &own);
            new.map_err(|error| error.to_string())?;
            let gone = workspace.remove(&file);
            gone.map_err(|error| error.to_string())?;
        }
        None => put(workspace, &file, &own)?,
    }
    answers(workspace, name, id, to)?;
    translations(
        workspace,
        &format!("{name}/{id}/"),
        &format!("{name}/{to}/"),
    )?;

    // Every place that came to it by name still does.
    let now = of(workspace, name, to).places;
    let lost = named.iter().find(|at| {
        let file = if at.file == file {
            None
        } else {
            Some(&at.file)
        };
        !now.iter().any(|now| {
            now.line == at.line.saturating_sub(1) && file.is_none_or(|file| *file == now.file)
        })
    });
    match lost {
        Some(at) => Err(format!(
            "{}:{} would not find it by the new id",
            at.file, at.line
        )),
        None => Ok(()),
    }
}

/// The calls whose screens read the collection `name` answer with `to` where
/// they can answer with `id`.
fn answers(workspace: &mut Workspace, name: &str, id: &str, to: &str) -> Result<(), String> {
    let calls = workspace.project().extensions.calls.iter();
    let reads = |call: &CallSpec| call.reads().contains(name);
    let calls: Vec<(String, CallSpec)> = calls
        .filter(|(_, call)| reads(call))
        .map(|(target, call)| (target.clone(), call.clone()))
        .collect();
    let new = |value: &Json| (value.as_str() == Some(id)).then(|| json!(to));
    for (target, call) in calls {
        let results: Vec<calls::Answer> = calls::answers(&call)
            .into_iter()
            .map(|mut answer| {
                answer.value = new(&answer.value).unwrap_or(answer.value);
                answer
            })
            .collect();
        if results != calls::answers(&call) {
            calls::set_answers(workspace, &target, &results)?;
        }
    }
    Ok(())
}

/// The translations that begin with `from` belong to what is `to` now.
fn translations(workspace: &mut Workspace, from: &str, to: &str) -> Result<(), String> {
    let mut changed = Vec::new();
    for translation in workspace.project().translations() {
        let moved = |entries: &IndexMap<String, EntryText>| -> IndexMap<String, EntryText> {
            let entries = entries.iter().map(|(key, entry)| {
                let key = match key.strip_prefix(from) {
                    Some(field) => format!("{to}{field}"),
                    None => key.clone(),
                };
                (key, entry.clone())
            });
            entries.collect()
        };
        let mut new = translation.clone();
        new.records = moved(&translation.records);
        new.unused.records = moved(&translation.unused.records);
        if new != *translation {
            changed.push(new);
        }
    }
    for translation in changed {
        let file = translation_file(&translation.language);
        put(workspace, &file, &exchange::file_of(&translation))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::Folder;

    const EXTENSIONS: &str = r#"{
  "calls": {
    "ui:Radio": {
      "kind": "ui",
      "module": "./Radio.tsx",
      "args_schema": { "first": { "type": "ref", "collection": "stations", "optional": true } },
      "returns_schema": { "type": "string" },
      "mock_return": "static",
      "other_mock_returns": ["music", "ship"],
      "collections": {
        "stations": {
          "display": { "title": "name" },
          "fields": {
            "name": { "type": "string", "localized": true },
            "at": { "type": "int", "editor": { "min": 520, "max": 1610 } },
            "logo": { "type": "asset", "kind": "ui", "optional": true },
            "next": { "type": "ref", "collection": "stations", "optional": true }
          }
        }
      }
    }
  }
}
"#;
    const MUSIC: &str =
        "# A dance orchestra\nid: music\norder: 1\nname: Music # said at the top\nat: 700\n";
    const SCENE: &str = "## start\n\n@call ui:Radio(first=\"music\") -> heard\n@if heard == \"music\"\nIt is music.\n@endif\n\n@ending x\n";

    fn game() -> (Folder, Workspace) {
        let folder = Folder::new("records");
        folder.write(
            "kuroko.json",
            r#"{ "schema_version": 1, "id": "a.b", "title": "T", "version": "1", "entry_scene": "a",
                 "variables": { "heard": { "type": "string", "default": "" } },
                 "locales": { "default": "en", "supported": ["en", "ja"] } }"#,
        );
        folder.write("ui/extensions.json", EXTENSIONS);
        folder.write("ui/Radio.tsx", "");
        folder.write("data/stations/music.yaml", MUSIC);
        folder.write(
            "data/stations/ship.yaml",
            "id: ship\norder: 2\nname: Ship\nat: 900\nnext: music\n",
        );
        folder.write("scenes/a.scene.md", SCENE);
        folder.write(
            "locales/ja.json",
            r#"{ "schema_version": 1, "language": "ja", "records": { "stations/music/name": { "source": "Music", "text": "音楽" } } }"#,
        );
        let workspace = Workspace::open(&folder.0).expect("a game");
        let wrong: Vec<_> = workspace.report().diagnostics.iter().collect();
        assert!(
            wrong
                .iter()
                .all(|one| one.severity != kuroko_script::Severity::Error),
            "{wrong:?}"
        );
        (folder, workspace)
    }

    fn ids(workspace: &Workspace) -> Vec<&str> {
        let records = workspace.project().collections["stations"].records.iter();
        records.map(|record| record.id.as_str()).collect()
    }

    #[test]
    fn a_value_is_set_and_the_rest_of_the_file_stays() {
        let (folder, mut game) = game();
        set(
            &mut game,
            "stations",
            "music",
            "name",
            Some(&json!("Dance music")),
        )
        .expect("set");
        set(&mut game, "stations", "music", "at", Some(&json!(710))).expect("set");
        let text = folder.read("data/stations/music.yaml");
        assert!(
            text.starts_with("# A dance orchestra\nid: music\norder: 1\n"),
            "{text}"
        );
        assert!(
            text.contains("name: \"Dance music\"") && text.contains("at: 710"),
            "{text}"
        );
        let gone = set(&mut game, "stations", "music", "at", None);
        assert!(gone.expect_err("it is needed").contains("needs"));
        assert!(set(&mut game, "stations", "music", "size", Some(&json!(1))).is_err());
        assert!(set(&mut game, "stations", "nobody", "at", Some(&json!(1))).is_err());
    }

    #[test]
    fn a_new_record_comes_last_with_an_id_of_its_own() {
        let (folder, mut game) = game();
        assert_eq!(
            suggest(&game, "stations", "Harbour Radio!"),
            "harbour_radio"
        );
        assert_eq!(suggest(&game, "stations", "Music"), "music_2");
        assert_eq!(suggest(&game, "stations", "??"), "new");
        let values = IndexMap::from([("name".to_owned(), json!("Harbour"))]);
        add(&mut game, "stations", "harbour", &values).expect("added");
        assert_eq!(
            folder.read("data/stations/harbour.yaml"),
            "id: harbour\norder: 3\nname: Harbour\nat: 520\n"
        );
        assert_eq!(ids(&game), ["music", "ship", "harbour"]);
        for taken in ["harbour", "Music", "a/b", ""] {
            assert!(
                add(&mut game, "stations", taken, &values).is_err(),
                "{taken}"
            );
        }
    }

    #[test]
    fn the_order_is_said_by_the_records() {
        let (folder, mut game) = game();
        arrange(&mut game, "stations", &["ship".to_owned()]).expect("arranged");
        assert_eq!(ids(&game), ["ship", "music"]);
        assert!(folder.read("data/stations/music.yaml").contains("order: 2"));
        assert!(
            folder
                .read("data/stations/music.yaml")
                .contains("name: Music # said at the top")
        );
    }

    #[test]
    fn another_id_goes_everywhere() {
        let (folder, mut game) = game();
        let uses = of(&game, "stations", "music");
        let lines: Vec<_> = uses
            .places
            .iter()
            .map(|at| (at.file.as_str(), at.line))
            .collect();
        assert_eq!(
            lines.len(),
            3,
            "the call, the branch and the other record: {lines:?}"
        );
        assert!(rename(&mut game, "stations", "music", "ship").is_err());
        rename(&mut game, "stations", "music", "dance").expect("renamed");
        assert_eq!(ids(&game), ["dance", "ship"]);
        let scene = folder.read("scenes/a.scene.md");
        assert!(
            scene.contains("first=\"dance\"") && scene.contains("heard == \"dance\""),
            "{scene}"
        );
        assert!(scene.contains("It is music."));
        assert!(
            folder
                .read("data/stations/ship.yaml")
                .contains("next: dance")
        );
        assert!(
            folder
                .read("ui/extensions.json")
                .contains(r#"["dance", "ship"]"#)
        );
        let made = folder.read("locales/ja.json");
        assert!(
            made.contains("stations/dance/name") && !made.contains("stations/music"),
            "{made}"
        );
        assert!(!folder.0.join("data/stations/music.yaml").exists());
        assert!(
            folder
                .read("data/stations/dance.yaml")
                .starts_with("# A dance orchestra\nid: dance\n")
        );
    }

    #[test]
    fn answers_are_declared_with_names_or_without() {
        let (folder, mut game) = game();
        let answer = |value: &str, name: Option<&str>| calls::Answer {
            value: json!(value),
            name: name.map(str::to_owned),
        };
        let plain = [answer("static", None), answer("harbour", None)];
        calls::set_answers(&mut game, "ui:Radio", &plain).expect("declared");
        let text = folder.read("ui/extensions.json");
        assert!(
            text.contains(r#""other_mock_returns": ["harbour"]"#),
            "{text}"
        );
        let named = [
            answer("harbour", None),
            answer("static", Some("Only noise")),
        ];
        calls::set_answers(&mut game, "ui:Radio", &named).expect("declared");
        let call = &game.project().extensions.calls["ui:Radio"];
        assert_eq!(calls::answers(call)[1], named[1]);
        assert_eq!(calls::answers(call)[0].name.as_deref(), Some("harbour"));
        assert!(!folder.read("ui/extensions.json").contains("mock_return"));
        let number = [calls::Answer {
            value: json!(3),
            name: None,
        }];
        for wrong in [&number[..], &[], &[answer("a", None), answer("a", None)]] {
            assert!(calls::set_answers(&mut game, "ui:Radio", wrong).is_err());
        }
    }
}
