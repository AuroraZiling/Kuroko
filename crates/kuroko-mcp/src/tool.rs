//! What a tool is: a name, the shape of its arguments, and what it does.

use std::path::Path;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use kuroko_tools::fault;
use schemars::{JsonSchema, SchemaGenerator, generate::SchemaSettings};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

type Run = Box<dyn Fn(&Path, Value) -> anyhow::Result<Answer> + Send + Sync>;

/// A tool of the server.
pub(crate) struct Tool {
    pub(crate) name: &'static str,
    title: &'static str,
    description: &'static str,
    schema: Value,
    /// Whether it changes files or what Studio shows.
    changes: bool,
    run: Run,
}

/// What a tool found.
#[derive(Debug)]
pub(crate) struct Answer {
    value: Value,
    /// A PNG to look at.
    picture: Option<Vec<u8>>,
    refused: bool,
}

impl Answer {
    /// `value` as JSON.
    pub(crate) fn new(value: &impl Serialize) -> anyhow::Result<Self> {
        Ok(Self {
            value: serde_json::to_value(value)?,
            picture: None,
            refused: false,
        })
    }

    /// The answer with a picture.
    pub(crate) fn with_picture(mut self, png: Vec<u8>) -> Self {
        self.picture = Some(png);
        self
    }

    /// Why a tool could not do its work, for the agent to read.
    pub(crate) fn refusal(error: &anyhow::Error) -> Self {
        Self {
            value: json!({ "error": format!("{error:#}") }),
            picture: None,
            refused: true,
        }
    }

    /// The result of `tools/call`.
    pub(crate) fn into_json(self) -> Value {
        let mut content = Vec::new();
        if let Some(png) = &self.picture {
            let data = STANDARD.encode(png);
            content.push(json!({ "type": "image", "data": data, "mimeType": "image/png" }));
        }
        content.push(json!({ "type": "text", "text": self.value.to_string() }));
        json!({
            "content": content,
            "structuredContent": self.value,
            "isError": self.refused,
        })
    }
}

impl Tool {
    /// A tool that only reads, with the arguments `A`.
    pub(crate) fn new<A: JsonSchema + DeserializeOwned>(
        name: &'static str,
        title: &'static str,
        description: &'static str,
        run: impl Fn(&Path, A) -> anyhow::Result<Answer> + Send + Sync + 'static,
    ) -> Self {
        let schema = schema::<A>();
        let run = move |game: &Path, arguments: Value| {
            let arguments = serde_json::from_value(arguments)
                .map_err(|error| anyhow::anyhow!("the arguments of {name} are wrong: {error}"))?;
            run(game, arguments)
        };
        Self {
            name,
            title,
            description,
            schema,
            changes: false,
            run: Box::new(run),
        }
    }

    /// The same tool, said to change something.
    pub(crate) fn changing(mut self) -> Self {
        self.changes = true;
        self
    }

    /// Its entry in `tools/list`.
    pub(crate) fn describe(&self) -> Value {
        json!({
            "name": self.name,
            "title": self.title,
            "description": self.description,
            "inputSchema": self.schema,
            "annotations": {
                "readOnlyHint": !self.changes,
                "destructiveHint": false,
                "openWorldHint": false,
            },
        })
    }

    /// Does its work on the game in the folder `game`. A fault of Kuroko's own
    /// is an answer as well: the client waits for one.
    pub(crate) fn call(&self, game: &Path, arguments: Value) -> anyhow::Result<Answer> {
        fault::caught(|| (self.run)(game, arguments)).unwrap_or_else(|said| {
            anyhow::bail!("{} failed, by a fault of Kuroko itself: {said}", self.name)
        })
    }
}

/// The JSON Schema of `A`, from its fields and their documentation.
fn schema<A: JsonSchema>() -> Value {
    let settings = SchemaSettings::draft2020_12().with(|settings| {
        settings.inline_subschemas = true;
        settings.meta_schema = None;
    });
    let schema = SchemaGenerator::new(settings).into_root_schema_for::<A>();
    let mut schema = Value::from(schema);
    if let Some(fields) = schema.as_object_mut() {
        // These are for readers of the code.
        fields.remove("title");
        fields.remove("description");
        fields.entry("properties").or_insert_with(|| json!({}));
    }
    plain(&mut schema);
    schema
}

/// What may be left out is left out, and need not be `null` as well.
fn plain(schema: &mut Value) {
    match schema {
        Value::Object(fields) => {
            if let Some(Value::Array(types)) = fields.get_mut("type") {
                types.retain(|name| name != "null");
                if let [only] = types.as_slice() {
                    let only = only.clone();
                    fields.insert("type".to_owned(), only);
                }
            }
            if let Some(Value::Array(ways)) = fields.get_mut("anyOf") {
                ways.retain(|way| way["type"] != "null");
                if let [Value::Object(only)] = ways.as_slice() {
                    let only = only.clone();
                    fields.remove("anyOf");
                    for (key, value) in only {
                        fields.entry(key).or_insert(value);
                    }
                }
            }
            if fields.get("default") == Some(&Value::Null) {
                fields.remove("default");
            }
            fields.values_mut().for_each(plain);
        }
        Value::Array(items) => items.iter_mut().for_each(plain),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize, JsonSchema)]
    struct Nothing {}

    #[test]
    fn a_fault_is_an_answer() {
        let tool = Tool::new("luck", "Luck", "", |_, _: Nothing| panic!("there is none"));
        let error = tool.call(Path::new("."), json!({})).expect_err("a fault");
        assert_eq!(
            error.to_string(),
            "luck failed, by a fault of Kuroko itself: there is none"
        );
    }
}
