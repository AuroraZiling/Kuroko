//! `data/<collection>/*.yaml`: the content that a game's own screens show and
//! that writers keep, such as exhibits, contacts or the stations of a radio.
//!
//! A call declares what a collection has, and every record of it is a file of
//! its own. A record is known by the `id` it says, never by its file, its title
//! or its place. Scripts pass ids; screens read the rest, and change nothing.

use std::collections::{BTreeMap, BTreeSet};

use indexmap::IndexMap;
use kuroko_script::{Code, Diagnostic, Span, Value, ValueType, diagnostic::did_you_mean};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use crate::{
    data::DataFile,
    extensions::{CallSpec, ReadFile, declared_in},
    fields::{Control, FieldHint, FieldType, ItemSpec, type_problem},
};

/// The folder of all collections.
pub(crate) const DATA: &str = "data/";
pub(crate) const RECORD_SUFFIX: &str = ".yaml";
/// What every record can say besides the fields of its collection.
const OWN_KEYS: [&str; 2] = ["id", "order"];

/// What a call says of a collection: what its records have, or whose it is.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct CollectionSpec {
    /// The call that declares it, for one that only reads it too. Nothing else
    /// is said then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// What it is called, for writers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is for, for writers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// What a list of its records shows.
    #[serde(skip_serializing_if = "Display::is_empty")]
    pub display: Display,
    /// What each record has, in the order it is asked for.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub fields: IndexMap<String, RecordField>,
}

/// The fields by which people know a record in a list.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Display {
    /// A text. Without one a record is called by its id.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// A picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

impl Display {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// One thing that every record of a collection has.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordField {
    /// Its type.
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// The kind of asset, where it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<crate::AssetKind>,
    /// The collection, where it is the id of a record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    /// What each value of a list is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<ItemSpec>,
    /// Whether a record may be without it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub optional: bool,
    /// Whether players read it, each in their language.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub localized: bool,
    /// Whether it can have several lines.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiline: bool,
    /// How an editor asks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<FieldHint>,
}

impl RecordField {
    /// The first thing that is wrong with it.
    fn problem(&self) -> Option<String> {
        let items = self.items.as_ref();
        let is = type_problem(self.field_type, self.kind, self.collection.as_ref(), items);
        let text = self.field_type == FieldType::String;
        let words = [("localized", self.localized), ("multiline", self.multiline)];
        let words = words.into_iter().find(|(_, said)| *said && !text);
        let words = words.map(|(word, _)| format!("is `{word}`, which only a string can be"));
        let lines = || {
            let control = self.editor.as_ref().and_then(|editor| editor.control);
            let one = self.multiline && control.is_some_and(|by| by != Control::Multiline);
            one.then(|| "is `multiline`, but its `control` is another".to_owned())
        };
        let hint = || {
            let hint = self.editor.as_ref()?;
            hint.problem(Some(self.field_type), items.map(|items| items.field_type))
        };
        is.or(words).or_else(lines).or_else(hint)
    }

    /// `found` as this field has it, or what it is instead.
    fn fit(&self, found: Value) -> Result<Value, String> {
        let fits = |value: Value, wanted: FieldType, what: &str| {
            let is = value.value_type();
            let wrong = || {
                let quotes = match (wanted.value_type(), is) {
                    (ValueType::String, ValueType::Int | ValueType::Float | ValueType::Bool) => {
                        ": put it in quotes"
                    }
                    _ => "",
                };
                format!("is {}, but {what} {is}{quotes}", wanted.as_str())
            };
            value.coerce(wanted.value_type()).ok_or_else(wrong)
        };
        match (fits(found, self.field_type, "this is")?, &self.items) {
            (Value::List(items), Some(item)) => {
                let items = items.into_iter();
                let items = items.map(|value| fits(value, item.field_type, "one of these is"));
                items.collect::<Result<_, _>>().map(Value::List)
            }
            // What a block of YAML ends with is no part of the words.
            (Value::String(text), _) => Ok(Value::String(text.trim_end_matches('\n').to_owned())),
            (value, _) => Ok(value),
        }
    }
}

/// One thing of a collection.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Record {
    /// What scripts, translations and other records call it.
    pub id: String,
    /// Project-relative path.
    pub file: String,
    /// Where it stands among the others: the lowest first, then those that do
    /// not say, by their ids.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<i64>,
    /// What it says, by field. One that it leaves out is not there.
    pub values: IndexMap<String, Value>,
}

/// A collection with its records.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Collection {
    /// What its records have.
    pub spec: CollectionSpec,
    /// The call that declares it.
    pub call: String,
    /// The file that does.
    pub declared: String,
    /// In their order.
    pub records: Vec<Record>,
    /// The files that cannot be read: there is a record in each, and nobody
    /// knows which.
    pub damaged: Vec<String>,
}

impl Collection {
    /// The record `id`.
    pub fn record(&self, id: &str) -> Option<&Record> {
        self.records.iter().find(|record| record.id == id)
    }

    /// What people know `record` by: its title, or else its id.
    pub fn title<'a>(&self, record: &'a Record) -> &'a str {
        let title = self.spec.display.title.as_ref();
        match title.and_then(|title| record.values.get(title)) {
            Some(Value::String(title)) if !title.trim().is_empty() => title,
            _ => &record.id,
        }
    }

    /// Whether a file that cannot be read could be that of the record `id`.
    pub(crate) fn may_have(&self, id: &str) -> bool {
        let end = format!("/{id}{RECORD_SUFFIX}");
        self.damaged.iter().any(|file| file.ends_with(&end))
    }
}

/// What a translation calls a text of a record.
pub(crate) fn text_key(collection: &str, record: &str, field: &str) -> String {
    format!("{collection}/{record}/{field}")
}

/// Whether `name` can be that of a collection, a record or a field: it is a
/// part of paths and of the keys of translations.
pub fn is_record_name(name: &str) -> bool {
    let part = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-');
    !name.is_empty() && name.chars().all(part)
}

/// The collections of a project, by name.
pub type Collections = BTreeMap<String, Collection>;

/// The collections that the calls declare, with their records, and the files
/// of those by path. The calls come with `ui/extensions.json` and the files of
/// the components.
pub(crate) fn read_collections(
    (calls, extensions, components): (
        &BTreeMap<String, CallSpec>,
        &DataFile,
        &BTreeMap<String, DataFile>,
    ),
    files: &BTreeSet<String>,
    read: &ReadFile<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Collections, BTreeMap<String, DataFile>) {
    let mut collections = Collections::new();
    for (target, call) in calls {
        let own = call.collections.iter();
        for (name, spec) in own.filter(|(_, spec)| spec.from.is_none()) {
            let file = declared_in(call, extensions, components);
            let mut wrong = |key: &str, message: String| {
                diagnostics.push(file.at_key(Code::Syntax, key, message));
            };
            if !is_record_name(name) {
                let message = format!("`{name}` cannot be the name of a collection");
                wrong(name, message);
                continue;
            }
            if let Some(known) = collections.get(name) {
                let other = &known.call;
                let message = format!("the collection `{name}` is declared by `{other}` already");
                let found = file.at_key(Code::Syntax, name, message);
                let help = format!("to read that one, write `{{ \"from\": \"{other}\" }}`");
                diagnostics.push(found.with_help(help));
                continue;
            }
            spec.validate(name, &mut wrong);
            let collection = Collection {
                spec: spec.clone(),
                call: target.clone(),
                declared: file.path.clone(),
                records: Vec::new(),
                damaged: Vec::new(),
            };
            collections.insert(name.clone(), collection);
        }
    }
    for call in calls.values() {
        let file = declared_in(call, extensions, components);
        references(call, file, &collections, diagnostics);
    }
    let mut data = BTreeMap::new();
    for (name, collection) in &mut collections {
        let folder = format!("{DATA}{name}/");
        let own = files.iter();
        for path in own.filter(|path| path.starts_with(&folder) && path.ends_with(RECORD_SUFFIX)) {
            let Some(file) = read(path, diagnostics) else {
                collection.damaged.push(path.clone());
                continue;
            };
            match read_record(&file, &collection.spec, diagnostics) {
                None => collection.damaged.push(path.clone()),
                Some(record) => match collection.record(&record.id) {
                    Some(known) => {
                        let (id, other) = (&record.id, &known.file);
                        let message = format!("`{other}` has the id `{id}` already");
                        let found = file.at_key(Code::Syntax, "id", message);
                        let help = "one of the two needs another id";
                        diagnostics.push(found.with_help(help));
                    }
                    None => collection.records.push(record),
                },
            }
            data.insert(path.clone(), file);
        }
        let records = &mut collection.records;
        records.sort_by(|a, b| {
            let place = |record: &Record| (record.order.is_none(), record.order);
            place(a).cmp(&place(b)).then_with(|| a.id.cmp(&b.id))
        });
    }
    // Nobody else says anything of a folder that is called almost like one.
    let folders = files.iter().filter_map(|file| {
        let (folder, name) = file.strip_prefix(DATA)?.split_once('/')?;
        name.ends_with(RECORD_SUFFIX).then_some((folder, file))
    });
    let folders: BTreeMap<&str, &String> = folders.collect();
    for (folder, file) in folders {
        let known = collections.keys().map(String::as_str);
        if !collections.contains_key(folder)
            && let Some(meant) = did_you_mean(folder, known)
        {
            let file = DataFile::new(file, String::new());
            let message = format!("there is no collection `{folder}`");
            let found = file.at_key(Code::UnknownReference, "id", message);
            let help = format!("did you mean `{DATA}{meant}/`?");
            diagnostics.push(found.with_help(help));
        }
    }
    (collections, data)
}

/// Reports what `call` says of collections that there are not.
fn references(
    call: &CallSpec,
    file: &DataFile,
    known: &Collections,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut unknown = |key: &str, message: String, name: &str| {
        let mut found = file.at_key(Code::UnknownReference, key, message);
        let meant = did_you_mean(name, known.keys().map(String::as_str));
        found.help = meant.map(|known| format!("did you mean `{known}`?"));
        diagnostics.push(found);
    };
    for (name, spec) in &call.collections {
        if let Some(from) = &spec.from
            && !known.get(name).is_some_and(|known| known.call == *from)
        {
            let message = format!("`{from}` declares no collection `{name}`");
            unknown(name, message, name);
        }
    }
    let args = call.args_schema.iter();
    let args = args.map(|(name, arg)| (name, &arg.collection, &arg.items));
    let fields = call.collections.values().flat_map(|spec| &spec.fields);
    let fields = fields.map(|(name, field)| (name, &field.collection, &field.items));
    for (key, collection, items) in args.chain(fields) {
        let of = items.as_ref().and_then(|items| items.collection.as_ref());
        if let Some(name) = collection.as_ref().or(of)
            && !known.contains_key(name)
        {
            let message = format!("`{key}` is of the collection `{name}`, which no call declares");
            unknown(key, message, name);
        }
    }
}

impl CollectionSpec {
    fn validate(&self, collection: &str, wrong: &mut dyn FnMut(&str, String)) {
        for (name, field) in &self.fields {
            if OWN_KEYS.contains(&name.as_str()) {
                let message = format!("every record has its own `{name}`: this needs another name");
                wrong(name, message);
            } else if !is_record_name(name) {
                wrong(name, format!("`{name}` cannot be the name of a field"));
            } else if let Some(problem) = field.problem() {
                wrong(name, format!("`{name}` of `{collection}` {problem}"));
            }
        }
        let Display { title, thumbnail } = &self.display;
        let shown = [
            ("title", title, FieldType::String),
            ("thumbnail", thumbnail, FieldType::Asset),
        ];
        for (what, name, wanted) in shown {
            let Some(name) = name else { continue };
            let is = self.fields.get(name).map(|field| field.field_type);
            if is != Some(wanted) {
                let wanted = wanted.as_str();
                let message = format!(
                    "the `{what}` of `{collection}` is one of its fields of the type `{wanted}`, not `{name}`"
                );
                wrong(what, message);
            }
        }
    }
}

/// What the file of a record says, by key, whatever its collection has.
pub fn record_values(text: &str) -> Result<IndexMap<String, Json>, Diagnostic> {
    DataFile::new("", text.to_owned()).yaml()
}

/// The record in `file`; `None` where that cannot be read, or says no id.
fn read_record(
    file: &DataFile,
    spec: &CollectionSpec,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Record> {
    let said: IndexMap<String, Json> = match file.yaml() {
        Ok(said) => said,
        Err(diagnostic) => {
            diagnostics.push(diagnostic);
            return None;
        }
    };
    let mut wrong = |key: &str, message: String, help: Option<String>| {
        let mut found = file.at_key(Code::Syntax, key, message);
        found.help = help;
        diagnostics.push(found);
    };
    let id = match said.get("id") {
        Some(Json::String(id)) if is_record_name(id) => id.clone(),
        Some(id) => {
            let message = format!("`{id}` cannot be an id: it has letters, digits, `_` and `-`");
            wrong("id", message, None);
            return None;
        }
        None => {
            let message = "a record needs an `id`, by which scripts know it";
            diagnostics.push(file.diagnostic(Code::Syntax, Span::default(), message));
            return None;
        }
    };
    let order = match said.get("order") {
        None | Some(Json::Null) => None,
        Some(order) => {
            if order.as_i64().is_none() {
                wrong("order", "`order` is a whole number".to_owned(), None);
            }
            order.as_i64()
        }
    };
    let mut values = IndexMap::new();
    for (name, field) in &spec.fields {
        let value = said.get(name).filter(|value| !value.is_null());
        let Some(value) = value else {
            if !field.optional {
                wrong("id", format!("`{id}` needs its `{name}`"), None);
            }
            continue;
        };
        let value = serde_json::from_value::<Value>(value.clone());
        let value =
            value.map_err(|_| format!("is {}, but this is none", field.field_type.as_str()));
        match value.and_then(|value| field.fit(value)) {
            Ok(value) => _ = values.insert(name.clone(), value),
            Err(problem) => wrong(name, format!("`{name}` {problem}"), None),
        }
    }
    for name in said.keys() {
        if !OWN_KEYS.contains(&name.as_str()) && !spec.fields.contains_key(name) {
            let message = format!("its collection has no field `{name}`");
            let meant = did_you_mean(name, spec.fields.keys().map(String::as_str));
            wrong(
                name,
                message,
                meant.map(|known| format!("did you mean `{known}`?")),
            );
        }
    }
    Some(Record {
        id,
        file: file.path.clone(),
        order,
        values,
    })
}
