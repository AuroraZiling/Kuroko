//! The content that a game's own screens show, in the player's language.

use kuroko_project::{AssetKind, FieldType};
use kuroko_script::Value;
use serde_json::{Map, Value as Json, json};

use crate::vm::Vm;

impl Vm {
    /// The records of `collection` in their order, each with its `id` and what
    /// it says by field: texts in the player's language, or as they were
    /// written where nobody translated them, and an asset as `{ key, file }`,
    /// the file being `null` while it is still to be made. Nothing for a
    /// collection that there is not.
    ///
    /// They are the same whatever the story does, and no part of a save.
    pub fn records(&self, collection: &str) -> Vec<Map<String, Json>> {
        let project = &self.story.project;
        let Some(known) = project.collections.get(collection) else {
            return Vec::new();
        };
        let teller = self.teller();
        let asset = |kind: Option<AssetKind>, key: &str| {
            let file = kind.and_then(|kind| project.asset(kind, key));
            json!({ "key": key, "file": file })
        };
        let records = known.records.iter().map(|record| {
            let mut said = Map::new();
            said.insert("id".to_owned(), json!(record.id));
            for (name, field) in &known.spec.fields {
                let Some(value) = record.values.get(name) else {
                    continue;
                };
                let items = field.items.as_ref();
                let of_assets = items.filter(|items| items.field_type == FieldType::Asset);
                let shown = match (value, of_assets) {
                    (Value::String(key), _) if field.field_type == FieldType::Asset => {
                        asset(field.kind, key)
                    }
                    (Value::List(keys), Some(items)) => {
                        let keys = keys.iter().map(Value::to_string);
                        keys.map(|key| asset(items.kind, &key)).collect()
                    }
                    (Value::String(_), _) if field.localized => {
                        let told = teller.record(collection, &record.id, name);
                        told.map_or_else(|| json!(value), |told| json!(told))
                    }
                    _ => json!(value),
                };
                said.insert(name.clone(), shown);
            }
            said
        });
        records.collect()
    }
}
