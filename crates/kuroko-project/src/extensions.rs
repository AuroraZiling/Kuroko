//! What a game's own TSX is for: `ui/extensions.json`, what `@call` may reach,
//! and the files that take the place of a part of the player.
//!
//! A call is declared in that file itself, or in a file of its own beside its
//! module that `components` names. Both become the same [`CallSpec`], so that
//! whoever checks, edits, plays or simulates a call knows one contract.

use std::collections::{BTreeMap, BTreeSet};

use indexmap::IndexMap;
use kuroko_script::{Code, Diagnostic, Value, ValueType};
use serde::{Deserialize, Serialize, de::IgnoredAny};

use crate::{
    assets::AssetKind,
    collections::CollectionSpec,
    data::DataFile,
    fields::{FieldHint, FieldType, ItemSpec, type_problem},
};

/// A part of the player that a file of the game takes the place of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct UiPart {
    /// What the player calls it: the function of `CustomUiApi` that takes it.
    pub name: &'static str,
    /// The file whose default export it is, project-relative.
    pub file: &'static str,
}

/// Every part of the player a game may bring itself.
pub const UI_PARTS: [UiPart; 7] = [
    UiPart {
        name: "title",
        file: "ui/TitleScreen.tsx",
    },
    UiPart {
        name: "dialogue",
        file: "ui/DialogueBox.tsx",
    },
    UiPart {
        name: "bubble",
        file: "ui/SpeechBubble.tsx",
    },
    UiPart {
        name: "chat",
        file: "ui/ChatScreen.tsx",
    },
    UiPart {
        name: "choices",
        file: "ui/ChoiceList.tsx",
    },
    UiPart {
        name: "menu",
        file: "ui/GameMenu.tsx",
    },
    UiPart {
        name: "hud",
        file: "ui/HudOverlay.tsx",
    },
];

/// The extensions file.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Extensions {
    /// The JSON Schema editors validate against.
    #[serde(rename = "$schema", skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// Every call target, by the name scripts use (`ui:NameInput`). Once a
    /// project is read, those that `components` leads to are among them.
    pub calls: BTreeMap<String, CallSpec>,
    /// The files that declare a call each, relative to `ui/`. One that is not
    /// named here is not read.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<String>,
}

/// What runs a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CallKind {
    /// A TSX component shown over the stage.
    Ui,
    /// A function without a view.
    Logic,
}

/// The contract of one call target.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallSpec {
    /// Matches the prefix of the target's name.
    pub kind: CallKind,
    /// What it is called, for writers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What it is for, for writers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The module implementing it, relative to `ui/`.
    pub module: String,
    /// The arguments it takes, by name, in the order they are declared.
    #[serde(default)]
    pub args_schema: IndexMap<String, ArgSpec>,
    /// What it returns; nothing when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_schema: Option<ReturnSpec>,
    /// The results a writer tells apart, by their names. They are what a
    /// playtest tries, the first in the place of a `mock_return`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<NamedResult>,
    /// What it returns in headless playtests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mock_return: Option<Value>,
    /// What else it may return, for a playtest that tries every way. Of a
    /// `bool` both values are tried anyway.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_mock_returns: Vec<Value>,
    /// The content that its screen shows, by name: declared here, or by
    /// another call that is named.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub collections: IndexMap<String, CollectionSpec>,
    /// The file that declares it, project-relative; `None` for one that
    /// `ui/extensions.json` declares itself.
    #[serde(skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub component: Option<String>,
}

/// One argument of a call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArgSpec {
    /// Its type.
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// The kind of asset, where it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<AssetKind>,
    /// The collection, where it is the id of a record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
    /// What each value of a list is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items: Option<ItemSpec>,
    /// Whether scripts may leave it out.
    #[serde(default)]
    pub optional: bool,
    /// How an editor asks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor: Option<FieldHint>,
}

impl ArgSpec {
    /// The type its value has in the story.
    pub fn value_type(&self) -> ValueType {
        self.field_type.value_type()
    }

    /// The collection it chooses from, one record or several.
    pub fn collection(&self) -> Option<&str> {
        let items = self.items.as_ref();
        let own = self.collection.as_ref();
        own.or(items.and_then(|items| items.collection.as_ref()))
            .map(String::as_str)
    }
}

/// A result of a call that has a name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamedResult {
    /// The value.
    pub value: Value,
    /// What it is called, for writers.
    pub name: String,
}

/// The result of a call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnSpec {
    /// Its type.
    #[serde(rename = "type")]
    pub value_type: ValueType,
}

impl CallSpec {
    /// The collections whose records its screen can show, by name.
    pub fn reads(&self) -> BTreeSet<&str> {
        let args = self.args_schema.values().filter_map(ArgSpec::collection);
        let own = self.collections.keys().map(String::as_str);
        own.chain(args).collect()
    }

    /// The project-relative path of the implementing module.
    pub fn module_path(&self) -> String {
        format!("ui/{}", self.module.trim_start_matches("./"))
    }

    /// Everything a playtest lets it return, its `mock_return` first. Nothing
    /// for a call that returns nothing.
    pub fn mock_returns(&self) -> Vec<Value> {
        let mut returns = Vec::from_iter(self.mock_return.clone());
        let both = match self.mock_return {
            Some(Value::Bool(mock)) => Some(Value::Bool(!mock)),
            _ => None,
        };
        for other in self.other_mock_returns.iter().cloned().chain(both) {
            if !returns.contains(&other) {
                returns.push(other);
            }
        }
        returns
    }
}

/// A file that declares one call.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Component {
    #[serde(rename = "$schema", default)]
    _schema: Option<IgnoredAny>,
    id: String,
    kind: CallKind,
    name: Option<String>,
    description: Option<String>,
    /// Relative to the file's own folder.
    module: String,
    #[serde(default)]
    args_schema: IndexMap<String, ArgSpec>,
    returns_schema: Option<ReturnSpec>,
    #[serde(default)]
    results: Vec<NamedResult>,
    mock_return: Option<Value>,
    #[serde(default)]
    other_mock_returns: Vec<Value>,
    #[serde(default)]
    collections: IndexMap<String, CollectionSpec>,
}

/// Where in `ui/` a reference to a component leads; `None` for one that leaves
/// it, or is no path to a JSON file.
fn component_path(reference: &str) -> Option<String> {
    let path = reference.strip_prefix("./").unwrap_or(reference);
    let odd = |part: &str| matches!(part, "" | "." | "..") || part.contains(['\\', ':']);
    let fine = path.ends_with(".json") && path != "extensions.json" && !path.split('/').any(odd);
    fine.then(|| format!("ui/{path}"))
}

/// Reads one file of the project, or reports why it cannot.
pub(crate) type ReadFile<'a> = dyn Fn(&str, &mut Vec<Diagnostic>) -> Option<DataFile> + 'a;

impl Extensions {
    /// What `file` registers. The calls of the components it names join its
    /// own; their files are the second half, by path.
    pub(crate) fn read(
        file: &DataFile,
        files: &BTreeSet<String>,
        read: &ReadFile<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (Self, BTreeMap<String, DataFile>) {
        let mut extensions: Self = match file.json() {
            Ok(extensions) => extensions,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                return Default::default();
            }
        };
        for (target, spec) in &mut extensions.calls {
            spec.validate(target, file, diagnostics);
        }
        let mut components = BTreeMap::new();
        for reference in &extensions.components {
            let mut wrong = |code, message: String, help: &str| {
                diagnostics.push(file.at_key(code, reference, message).with_help(help));
            };
            let Some(path) = component_path(reference) else {
                let message = format!("`{reference}` is no JSON file inside `ui/`");
                let help = "name it from `ui/` on, as `./Tuner/component.json`";
                wrong(Code::Syntax, message, help);
                continue;
            };
            if components.contains_key(&path) {
                let message = format!("`{reference}` is named twice");
                wrong(Code::Syntax, message, "one of the two is enough");
                continue;
            }
            if !files.contains(&path) {
                let message = format!("there is no component `{path}`");
                let help = "write the file, or take it out of `components`";
                wrong(Code::UnknownReference, message, help);
                continue;
            }
            let Some(own) = read(&path, diagnostics) else {
                continue;
            };
            match own.json::<Component>() {
                Err(diagnostic) => diagnostics.push(diagnostic),
                Ok(component) => {
                    let (target, mut spec) = component.resolve(&path);
                    let known = extensions.calls.get(&target);
                    if let Some(known) = known {
                        let other = known.component.as_deref().unwrap_or(&file.path);
                        let message = format!("`{target}` is declared in `{other}` already");
                        let conflict = own.at_key(Code::Syntax, "id", message);
                        diagnostics.push(conflict.with_help("one of the two has to go"));
                    } else {
                        spec.validate(&target, &own, diagnostics);
                        extensions.calls.insert(target, spec);
                    }
                }
            }
            components.insert(path, own);
        }
        (extensions, components)
    }
}

/// The file that declares `call`: its component, or else `extensions`.
pub(crate) fn declared_in<'a>(
    call: &CallSpec,
    extensions: &'a DataFile,
    components: &'a BTreeMap<String, DataFile>,
) -> &'a DataFile {
    let own = call.component.as_ref();
    own.and_then(|path| components.get(path))
        .unwrap_or(extensions)
}

impl Component {
    /// Its target, and the call it declares in the file `path`.
    fn resolve(self, path: &str) -> (String, CallSpec) {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let folder = folder.strip_prefix("ui").unwrap_or(folder);
        let module = self.module.trim_start_matches("./");
        let spec = CallSpec {
            kind: self.kind,
            name: self.name,
            description: self.description,
            module: format!(".{folder}/{module}"),
            args_schema: self.args_schema,
            returns_schema: self.returns_schema,
            results: self.results,
            mock_return: self.mock_return,
            other_mock_returns: self.other_mock_returns,
            collections: self.collections,
            component: Some(path.to_owned()),
        };
        (self.id, spec)
    }
}

impl CallSpec {
    /// Reports what is wrong with the call `target` in the file that declares
    /// it, and brings its results into the type they have.
    fn validate(&mut self, target: &str, file: &DataFile, diagnostics: &mut Vec<Diagnostic>) {
        // A component has its name in one place only, whatever it is called there.
        let mut wrong = |code, key: &str, message: String| {
            diagnostics.push(file.at_key(code, key, message));
        };
        let prefix = match self.kind {
            CallKind::Ui => "ui:",
            CallKind::Logic => "logic:",
        };
        if !target.starts_with(prefix) {
            let message = format!("`{target}` must start with `{prefix}`, as its kind says");
            wrong(Code::Syntax, target, message);
        }
        if self.module.split('/').any(|part| part == "..") {
            let place = match &self.component {
                Some(_) => "the folder of its component",
                None => "`ui/`",
            };
            let message = format!("the module of `{target}` must be inside {place}");
            wrong(Code::Syntax, target, message);
        }
        for (name, arg) in &self.args_schema {
            let items = arg.items.as_ref();
            let is = type_problem(arg.field_type, arg.kind, arg.collection.as_ref(), items);
            let hint = arg.editor.as_ref();
            let hint = || {
                let items = items.map(|items| items.field_type);
                hint.and_then(|hint| hint.problem(Some(arg.field_type), items))
            };
            if let Some(problem) = is.or_else(hint) {
                wrong(
                    Code::Syntax,
                    name,
                    format!("`{name}` of `{target}` {problem}"),
                );
            }
        }
        let expected = self.returns_schema.as_ref().map(|schema| schema.value_type);
        let mut fit = |value: &mut Value, is: &str| {
            if let Some(fits) = expected.and_then(|expected| value.clone().coerce(expected)) {
                *value = fits;
                return;
            }
            let found = value.value_type();
            let expected = expected.map_or("nothing", ValueType::as_str);
            let message = format!("`{target}` returns {expected}, but {is} {found}");
            wrong(Code::Variable, target, message);
        };
        for result in &mut self.results {
            fit(&mut result.value, "one of its `results` is");
        }
        if let Some(mock) = &mut self.mock_return {
            fit(mock, "its `mock_return` is");
        }
        for mock in &mut self.other_mock_returns {
            fit(mock, "one of its `other_mock_returns` is");
        }
        self.settle(target, &mut wrong);
        if self.returns_schema.is_some() && self.mock_return.is_none() {
            let message = format!("`{target}` returns a value, so it needs a `mock_return`");
            diagnostics.push(
                file.at_key(Code::Variable, target, message)
                    .with_help("headless playtests use it in place of the real call"),
            );
        }
    }

    /// Makes the named results what a playtest tries, once they agree with what
    /// else is said about that.
    fn settle(&mut self, target: &str, wrong: &mut dyn FnMut(Code, &str, String)) {
        if self.results.is_empty() {
            return;
        }
        for (at, result) in self.results.iter().enumerate() {
            let mut before = self.results[..at].iter();
            if before.any(|other| other.value == result.value || other.name == result.name) {
                let message = format!("two `results` of `{target}` are `{}`", result.name);
                wrong(Code::Syntax, "results", message);
            }
        }
        let named = |value: &Value| self.results.iter().any(|result| result.value == *value);
        let mut mocks = self.mock_return.iter().chain(&self.other_mock_returns);
        if let Some(stray) = mocks.find(|mock| !named(mock)) {
            let message = format!("`{target}` may return `{stray}`, which its `results` leave out");
            wrong(Code::Variable, "results", message);
        }
        let mut values = self.results.iter().map(|result| result.value.clone());
        if self.mock_return.is_none() {
            self.mock_return = values.next();
        }
        for value in values {
            if self.mock_return.as_ref() != Some(&value)
                && !self.other_mock_returns.contains(&value)
            {
                self.other_mock_returns.push(value);
            }
        }
    }
}
