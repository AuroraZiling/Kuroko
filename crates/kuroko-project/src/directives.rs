//! `directives.yaml`: a project's own directives, made of built-in ones.

use std::collections::BTreeMap;

use indexmap::IndexMap;
use kuroko_script::{Code, Diagnostic, Shorthand, Shorthands};
use serde::Deserialize;

use crate::{data::DataFile, fields::FieldHint};

/// The file of a project's own directives.
pub const DIRECTIVES_FILE: &str = "directives.yaml";

/// How an editor asks for the parameters of the project's own directives, by
/// directive and parameter. What a directive does is the same without them.
pub type DirectiveFields = BTreeMap<String, IndexMap<String, FieldHint>>;

/// One directive as the file has it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Definition {
    #[serde(default)]
    description: String,
    /// What each parameter is where a script leaves it out; nothing for one
    /// that has to be given.
    #[serde(default)]
    params: BTreeMap<String, Option<Given>>,
    /// How an editor asks for them.
    #[serde(default)]
    fields: IndexMap<String, FieldHint>,
    /// The built-in directives it stands for.
    #[serde(rename = "do")]
    lines: Vec<String>,
}

/// A value as YAML has it.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Given {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl Given {
    fn text(self) -> String {
        match self {
            Given::Bool(given) => given.to_string(),
            Given::Int(given) => given.to_string(),
            Given::Float(given) => given.to_string(),
            Given::Text(given) => given,
        }
    }
}

/// The directives in `file`. One with a mistake in it is reported, and is
/// there all the same: a script that uses it says what comes of that.
pub(crate) fn read_directives(
    file: &DataFile,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Shorthands, DirectiveFields) {
    let mut known = Shorthands::default();
    let mut fields = DirectiveFields::new();
    // An empty file is a file without directives.
    let definitions: Option<BTreeMap<String, Definition>> = match file.yaml() {
        Ok(definitions) => definitions,
        Err(diagnostic) => {
            diagnostics.push(diagnostic);
            return (known, fields);
        }
    };
    for (name, definition) in definitions.unwrap_or_default() {
        let params = definition.params.into_iter();
        let shorthand = Shorthand {
            description: definition.description,
            params: params
                .map(|(param, given)| (param, given.map(Given::text)))
                .collect(),
            lines: definition.lines,
        };
        for problem in shorthand.problems(&name) {
            let message = match problem.at == name {
                true => problem.message,
                false => format!("in `@{name}`: {}", problem.message),
            };
            let mut wrong = file.at_key(Code::Syntax, &problem.at, message);
            wrong.help = problem.help;
            diagnostics.push(wrong);
        }
        for (param, hint) in &definition.fields {
            let problem = match shorthand.params.contains_key(param) {
                true => hint.problem(None, None),
                false => Some("is no parameter of it".to_owned()),
            };
            if let Some(problem) = problem {
                let message = format!("in the `fields` of `@{name}`: `{param}` {problem}");
                diagnostics.push(file.at_key(Code::Syntax, param, message));
            }
        }
        if !definition.fields.is_empty() {
            fields.insert(name.clone(), definition.fields);
        }
        known.insert(name, shorthand);
    }
    (known, fields)
}
