//! `ui/extensions.json`: what `@call` may reach.

use std::collections::BTreeMap;

use kuroko_script::{Code, Diagnostic, Value, ValueType};
use serde::{Deserialize, Serialize};

use crate::data::DataFile;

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
            let Some(mock) = &spec.mock_return else {
                if spec.returns_schema.is_some() {
                    let message =
                        format!("`{target}` returns a value, so it needs a `mock_return`");
                    diagnostics.push(
                        file.at_key(Code::Variable, target, message)
                            .with_help("headless playtests use it in place of the real call"),
                    );
                }
                continue;
            };
            let found = mock.value_type();
            let expected = spec.returns_schema.as_ref().map(|schema| schema.value_type);
            match expected.and_then(|expected| mock.clone().coerce(expected)) {
                Some(value) => spec.mock_return = Some(value),
                None => {
                    let expected = expected.map_or("nothing", ValueType::as_str);
                    let message =
                        format!("`{target}` returns {expected}, but its `mock_return` is {found}");
                    diagnostics.push(file.at_key(Code::Variable, target, message));
                }
            }
        }
    }
}
