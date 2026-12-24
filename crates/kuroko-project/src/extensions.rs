//! What a game's own TSX is for: `ui/extensions.json`, what `@call` may reach,
//! and the files that take the place of a part of the player.

use std::collections::BTreeMap;

use kuroko_script::{Code, Diagnostic, Value, ValueType};
use serde::{Deserialize, Serialize};

use crate::data::DataFile;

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
    /// Every call target, by the name scripts use (`ui:NameInput`).
    pub calls: BTreeMap<String, CallSpec>,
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
    /// The module implementing it, relative to `ui/`.
    pub module: String,
    /// The arguments it takes, by name.
    #[serde(default)]
    pub args_schema: BTreeMap<String, ArgSpec>,
    /// What it returns; nothing when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub returns_schema: Option<ReturnSpec>,
    /// What it returns in headless playtests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mock_return: Option<Value>,
    /// What else it may return, for a playtest that tries every way. Of a
    /// `bool` both values are tried anyway.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub other_mock_returns: Vec<Value>,
}

/// One argument of a call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArgSpec {
    /// Its type.
    #[serde(rename = "type")]
    pub value_type: ValueType,
    /// Whether scripts may leave it out.
    #[serde(default)]
    pub optional: bool,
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

impl Extensions {
    pub(crate) fn validate(&mut self, file: &DataFile, diagnostics: &mut Vec<Diagnostic>) {
        for (target, spec) in &mut self.calls {
            let prefix = match spec.kind {
                CallKind::Ui => "ui:",
                CallKind::Logic => "logic:",
            };
            if !target.starts_with(prefix) {
                let message = format!("`{target}` must start with `{prefix}`, as its kind says");
                diagnostics.push(file.at_key(Code::Syntax, target, message));
            }
            if spec.module.split('/').any(|part| part == "..") {
                let message = format!("the module of `{target}` must be inside `ui/`");
                diagnostics.push(file.at_key(Code::Syntax, target, message));
            }
            if spec.returns_schema.is_some() && spec.mock_return.is_none() {
                let message = format!("`{target}` returns a value, so it needs a `mock_return`");
                diagnostics.push(
                    file.at_key(Code::Variable, target, message)
                        .with_help("headless playtests use it in place of the real call"),
                );
            }
            let expected = spec.returns_schema.as_ref().map(|schema| schema.value_type);
            let mut fit = |mock: &mut Value, is: &str| {
                if let Some(value) = expected.and_then(|expected| mock.clone().coerce(expected)) {
                    *mock = value;
                    return;
                }
                let found = mock.value_type();
                let expected = expected.map_or("nothing", ValueType::as_str);
                let message = format!("`{target}` returns {expected}, but {is} {found}");
                diagnostics.push(file.at_key(Code::Variable, target, message));
            };
            if let Some(mock) = &mut spec.mock_return {
                fit(mock, "its `mock_return` is");
            }
            for mock in &mut spec.other_mock_returns {
                fit(mock, "one of its `other_mock_returns` is");
            }
        }
    }
}
