//! How a value is asked for in an editor: the hints that a call's arguments, a
//! project's own directives and what else is filled in by hand have in common.
//! They change what an editor shows, and nothing about what is valid.

use kuroko_script::{Value, ValueType};
use serde::{Deserialize, Deserializer, Serialize};

use crate::assets::AssetKind;

/// What an argument is: a type of value, or something of the game by its name,
/// which is a string where it is evaluated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    /// `true` or `false`.
    Bool,
    /// A whole number.
    Int,
    /// A number.
    Float,
    /// Text.
    String,
    /// A list of values.
    List,
    /// The key of an asset, of the kind that is said beside it.
    Asset,
    /// The id of a character.
    Character,
    /// A label, as `#label` or `scene#label`.
    Label,
    /// The id of a record, of the collection that is said beside it.
    Ref,
}

impl FieldType {
    /// The type that its value has in the story.
    pub fn value_type(self) -> ValueType {
        match self {
            FieldType::Bool => ValueType::Bool,
            FieldType::Int => ValueType::Int,
            FieldType::Float => ValueType::Float,
            FieldType::List => ValueType::List,
            FieldType::String
            | FieldType::Asset
            | FieldType::Character
            | FieldType::Label
            | FieldType::Ref => ValueType::String,
        }
    }

    /// The name used in schemas and messages.
    pub fn as_str(self) -> &'static str {
        match self {
            FieldType::Asset => "asset",
            FieldType::Character => "character",
            FieldType::Label => "label",
            FieldType::Ref => "ref",
            plain => plain.value_type().as_str(),
        }
    }
}

/// What each value of a list is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemSpec {
    /// Its type, which is no list again.
    #[serde(rename = "type")]
    pub field_type: FieldType,
    /// The kind of asset, where it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<AssetKind>,
    /// The collection, where it is the id of a record.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
}

/// A control an editor has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Control {
    /// A line of text.
    Text,
    /// Text of several lines.
    Multiline,
    /// A number with steps.
    Number,
    /// A number between `min` and `max`.
    Slider,
    /// On or off.
    Switch,
    /// One of the `options`.
    Select,
    /// Any of the `options`.
    MultiSelect,
    /// A color.
    Color,
    /// A picture of the project's, of the `kind` that is said.
    Image,
    /// A sound of the project's, of the `kind` that is said.
    Audio,
    /// A character.
    Character,
    /// A label.
    Label,
    /// A variable of the story, whose value is given.
    Variable,
}

impl Control {
    /// The name used in files and messages.
    pub fn as_str(self) -> &'static str {
        match self {
            Control::Text => "text",
            Control::Multiline => "multiline",
            Control::Number => "number",
            Control::Slider => "slider",
            Control::Switch => "switch",
            Control::Select => "select",
            Control::MultiSelect => "multi-select",
            Control::Color => "color",
            Control::Image => "image",
            Control::Audio => "audio",
            Control::Character => "character",
            Control::Label => "label",
            Control::Variable => "variable",
        }
    }

    /// Whether it can give what `field` takes.
    fn gives(self, field: FieldType) -> bool {
        use FieldType as Is;
        match self {
            Control::Variable => true,
            Control::Text | Control::Multiline | Control::Color => field == Is::String,
            Control::Number | Control::Slider => matches!(field, Is::Int | Is::Float),
            Control::Switch => field == Is::Bool,
            Control::Select => matches!(field, Is::Int | Is::Float | Is::String | Is::Ref),
            Control::MultiSelect => field == Is::List,
            Control::Image | Control::Audio => field == Is::Asset,
            Control::Character => field == Is::Character,
            Control::Label => field == Is::Label,
        }
    }
}

/// How a value is asked for.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct FieldHint {
    /// What it is called, for writers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// A few words about it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub help: Option<String>,
    /// The control; the usual one for its type when absent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub control: Option<Control>,
    /// What is chosen from: `image` and `audio` need it where no type says it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<AssetKind>,
    /// What there is to choose from.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<FieldOption>,
    /// The least a number is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// The most a number is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// How far one step of it goes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// Whether it is out of the way with others that are seldom needed.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub advanced: bool,
}

/// One of the values to choose from. In a file it can be the value alone.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FieldOption {
    /// The value.
    pub value: Value,
    /// What it is called, for writers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl<'de> Deserialize<'de> for FieldOption {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Named {
            value: Value,
            label: Option<String>,
        }
        #[derive(Deserialize)]
        #[serde(untagged, expecting = "expected a value, or `value` and `label`")]
        enum Written {
            Named(Named),
            Alone(Value),
        }
        Ok(match Written::deserialize(from)? {
            Written::Named(Named { value, label }) => Self { value, label },
            Written::Alone(value) => Self { value, label: None },
        })
    }
}

/// The kinds of assets that something may be said to be.
const PICTURES: [AssetKind; 5] = [
    AssetKind::Bg,
    AssetKind::Cg,
    AssetKind::Prop,
    AssetKind::Ui,
    AssetKind::Mask,
];
const SOUNDS: [AssetKind; 4] = [
    AssetKind::Bgm,
    AssetKind::Bgs,
    AssetKind::Se,
    AssetKind::Voice,
];

/// What is wrong with `kind` as the kind of an asset that somebody chooses, by
/// a control for pictures or sounds or, without one, by either.
pub(crate) fn kind_problem(control: Option<Control>, kind: Option<AssetKind>) -> Option<String> {
    let may: Vec<AssetKind> = match control {
        Some(Control::Image) => PICTURES.to_vec(),
        Some(Control::Audio) => SOUNDS.to_vec(),
        _ => [&PICTURES[..], &SOUNDS, &[AssetKind::Video]].concat(),
    };
    if kind.is_some_and(|kind| may.contains(&kind)) {
        return None;
    }
    let names: Vec<_> = may
        .iter()
        .map(|kind| format!("`{}`", kind.as_str()))
        .collect();
    Some(format!("needs a `kind`: {}", names.join(", ")))
}

/// What is wrong with what is said beside the type of a value: what a kind of
/// asset, a collection and the values of a list are for.
pub(crate) fn type_problem(
    field: FieldType,
    kind: Option<AssetKind>,
    collection: Option<&String>,
    items: Option<&ItemSpec>,
) -> Option<String> {
    match (field, items) {
        (FieldType::List, Some(items)) if items.field_type == FieldType::List => {
            return Some("has lists in its list".to_owned());
        }
        (FieldType::List, Some(items)) => {
            let own = type_problem(
                items.field_type,
                items.kind,
                items.collection.as_ref(),
                None,
            );
            if own.is_some() {
                return own;
            }
        }
        (_, Some(_)) => return Some("has `items`, which are for a list".to_owned()),
        _ => {}
    }
    match (field, collection) {
        (FieldType::Ref, None) => {
            return Some("needs the `collection` whose records it can be".to_owned());
        }
        (FieldType::Ref, _) | (_, None) => {}
        _ => return Some("has a `collection`, which is for a `ref`".to_owned()),
    }
    match field {
        FieldType::Asset => kind_problem(None, kind),
        _ => kind.map(|_| "has a `kind`, which is for assets".to_owned()),
    }
}

impl FieldHint {
    /// The first thing that is wrong with it, for a value that is `field`, a
    /// list of `items` perhaps; `None` for one that is only ever text, as a
    /// directive's.
    pub(crate) fn problem(
        &self,
        field: Option<FieldType>,
        items: Option<FieldType>,
    ) -> Option<String> {
        let control = self.control;
        if let (Some(control), Some(field)) = (control, field)
            && !control.gives(field)
        {
            let (control, field) = (control.as_str(), field.as_str());
            return Some(format!(
                "has the control `{control}`, which gives no {field}"
            ));
        }
        let choosing = matches!(control, Some(Control::Select | Control::MultiSelect));
        // The game itself says which records, files and characters there are.
        let known = |of: Option<FieldType>| {
            use FieldType as Is;
            matches!(of, Some(Is::Ref | Is::Asset | Is::Character | Is::Label))
        };
        if choosing && self.options.is_empty() && !known(field) && !known(items) {
            return Some("needs `options` to choose from".to_owned());
        }
        if control.is_some() && !choosing && !self.options.is_empty() {
            return Some("has `options`, which only `select` and `multi-select` show".to_owned());
        }
        let field = field.map(FieldType::value_type);
        if let Some(field) = field.filter(|field| *field != ValueType::List) {
            let wrong = self.options.iter().map(|option| option.value.value_type());
            let wrong = wrong.into_iter().find(|found| !field.accepts(*found));
            if let Some(found) = wrong {
                return Some(format!("is {field}, but one of its `options` is {found}"));
            }
        }
        let limits = [self.min, self.max, self.step];
        let numeric = match (control, field) {
            (Some(control), _) => matches!(control, Control::Number | Control::Slider),
            (None, field) => field.is_some_and(ValueType::is_numeric) && self.options.is_empty(),
        };
        if !numeric && limits.iter().any(Option::is_some) {
            return Some("has `min`, `max` or `step`, which are for numbers".to_owned());
        }
        if control == Some(Control::Slider) && (self.min.is_none() || self.max.is_none()) {
            return Some("needs `min` and `max` for its slider".to_owned());
        }
        if self.min.zip(self.max).is_some_and(|(min, max)| min >= max) {
            return Some("has a `min` that is not below its `max`".to_owned());
        }
        if self.step.is_some_and(|step| step <= 0.0) {
            return Some("has a `step` that goes nowhere".to_owned());
        }
        let by_kind = matches!(control, Some(Control::Image | Control::Audio));
        match field {
            Some(_) if self.kind.is_some() => {
                Some("says its `kind` in `editor`; it belongs beside its `type`".to_owned())
            }
            None if by_kind => kind_problem(control, self.kind),
            None if self.kind.is_some() => {
                Some("has a `kind`, which is for `image` and `audio`".to_owned())
            }
            _ => None,
        }
    }
}
