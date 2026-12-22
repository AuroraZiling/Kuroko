//! Story variables.

use std::collections::BTreeMap;

use kuroko_project::VariableDecl;
use kuroko_script::Value;
use serde::{Deserialize, Serialize};

/// The story's variables. They roll back and are saved.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StoryVars(pub(crate) BTreeMap<String, Value>);

impl StoryVars {
    /// Every declared variable at its default.
    pub(crate) fn defaults(declared: &BTreeMap<String, VariableDecl>) -> Self {
        Self(
            declared
                .iter()
                .map(|(name, d)| (name.clone(), d.default.clone()))
                .collect(),
        )
    }

    /// The declared variables, with the values of `saved` that still fit.
    pub(crate) fn restored(declared: &BTreeMap<String, VariableDecl>, saved: &Self) -> Self {
        let value = |name: &String, declared: &VariableDecl| {
            let saved = saved.0.get(name).cloned();
            saved
                .and_then(|value| value.coerce(declared.value_type))
                .unwrap_or_else(|| declared.default.clone())
        };
        Self(
            declared
                .iter()
                .map(|(name, d)| (name.clone(), value(name, d)))
                .collect(),
        )
    }

    /// The value of a variable.
    pub fn get(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }

    /// Every variable with its value, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }
}
