//! What a screen or a function of the game's own can answer, as its
//! declaration says it.

use kuroko_project::CallSpec;
use kuroko_script::Value;
use kuroko_tools::change;
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};

use crate::workspace::Workspace;

/// The declaration of every call that is no component of its own.
pub(crate) const EXTENSIONS: &str = "ui/extensions.json";

/// One of the things that a call can answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Answer {
    pub(crate) value: Json,
    /// What writers know it by; without one it is called by its value.
    #[serde(default)]
    pub(crate) name: Option<String>,
}

/// What `call` can answer, the usual first.
pub(crate) fn answers(call: &CallSpec) -> Vec<Answer> {
    let name = |value: &Value| {
        let known = call.results.iter().find(|result| result.value == *value);
        known.map(|result| result.name.clone())
    };
    let answers = call.mock_returns().into_iter();
    answers
        .map(|value| Answer {
            name: name(&value),
            value: json!(value),
        })
        .collect()
}

/// Declares that `target` can answer these, the first being the usual one: in
/// its list of `results` where they have names, and else in what playtests let
/// it return.
pub(crate) fn set_answers(
    workspace: &mut Workspace,
    target: &str,
    answers: &[Answer],
) -> Result<(), String> {
    let call = workspace.project().extensions.calls.get(target);
    let call = call.ok_or_else(|| format!("the game declares no `{target}`"))?;
    let Some(returns) = call.returns_schema.as_ref().map(|schema| schema.value_type) else {
        return Err(format!("`{target}` answers nothing"));
    };
    let [first, others @ ..] = answers else {
        return Err(format!("`{target}` has to answer something"));
    };
    for (at, answer) in answers.iter().enumerate() {
        let value = serde_json::from_value::<Value>(answer.value.clone());
        let fits = value.is_ok_and(|value| value.coerce(returns).is_some());
        if !fits {
            let wanted = returns.as_str();
            return Err(format!(
                "`{target}` answers with {wanted}, not `{}`",
                answer.value
            ));
        }
        if answers[..at]
            .iter()
            .any(|other| other.value == answer.value)
        {
            return Err(format!("`{}` is there twice", answer.value));
        }
    }

    let (file, place) = match &call.component {
        Some(file) => (file.clone(), Vec::new()),
        None => (EXTENSIONS.to_owned(), vec!["calls", target]),
    };
    let named = !call.results.is_empty() || answers.iter().any(|answer| answer.name.is_some());
    let mut text = workspace
        .text(&file)
        .ok_or_else(|| format!("the game has no file `{file}`"))?
        .to_owned();
    let mut set = |key: &str, value: Option<Json>| -> Result<(), String> {
        let path: Vec<&str> = place.iter().copied().chain([key]).collect();
        text = change::calls(&text, &path, value.as_ref())?;
        Ok(())
    };
    if named {
        let results = answers.iter().map(|answer| {
            let name = answer.name.as_deref().map(str::trim);
            let name = name.filter(|name| !name.is_empty());
            let shown = || match &answer.value {
                Json::String(text) if !text.is_empty() => text.clone(),
                value => value.to_string(),
            };
            let name = name.map_or_else(shown, str::to_owned);
            json!({ "value": answer.value, "name": name })
        });
        // The first of them is the usual one.
        set("results", Some(results.collect()))?;
        set("mock_return", None)?;
        set("other_mock_returns", None)?;
    } else {
        set("mock_return", Some(first.value.clone()))?;
        let others: Vec<_> = others.iter().map(|answer| &answer.value).collect();
        let others = (!others.is_empty()).then(|| json!(others));
        set("other_mock_returns", others)?;
    }
    workspace
        .put(&file, &text)
        .map_err(|error| error.to_string())
}
