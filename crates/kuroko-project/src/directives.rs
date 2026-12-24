//! `directives.yaml`: a project's own directives, made of built-in ones.

use std::collections::BTreeMap;

use kuroko_script::{Code, Diagnostic, Shorthand, Shorthands};
use serde::Deserialize;

use crate::data::DataFile;

/// The file of a project's own directives.
pub const DIRECTIVES_FILE: &str = "directives.yaml";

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
pub(crate) fn read_directives(file: &DataFile, diagnostics: &mut Vec<Diagnostic>) -> Shorthands {
    let mut known = Shorthands::default();
    // An empty file is a file without directives.
    let definitions: Option<BTreeMap<String, Definition>> = match file.yaml() {
        Ok(definitions) => definitions,
        Err(diagnostic) => {
            diagnostics.push(diagnostic);
            return known;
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
        known.insert(name, shorthand);
    }
    known
}
