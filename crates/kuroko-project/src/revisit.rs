//! What players can go back to, as `kuroko.json` has it: the parts on the map
//! of the story, and the scenes the gallery plays again.

use std::{collections::BTreeMap, fmt};

use kuroko_script::Value;
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{self, value::MapAccessDeserializer},
};

use crate::graph::NodeId;

/// The map of the story that players have in the menu.
///
/// In `kuroko.json` it is the word for what it [shows](FlowchartView), or an
/// object with that and the labels that are not on it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Flowchart {
    /// How much of the story it shows.
    pub show: FlowchartView,
    /// The labels it leaves out, as `scene#label`. The ways through them are
    /// drawn as if they were not there.
    pub hidden: Vec<String>,
}

/// How much of the story the map shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlowchartView {
    /// There is no map.
    #[default]
    Off,
    /// The labels the player has read.
    Visited,
    /// Every label; those not read yet say only that they are there.
    Full,
}

impl Flowchart {
    /// Whether players have a map.
    pub fn is_on(&self) -> bool {
        self.show != FlowchartView::Off
    }

    /// Whether it leaves `label` out.
    pub fn hides(&self, label: &NodeId) -> bool {
        let named = |id: &String| id.split_once('#') == Some((&label.scene, &label.label));
        self.hidden.iter().any(named)
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// [`Flowchart`] as an object.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Whole {
    show: FlowchartView,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<String>,
}

impl Serialize for Flowchart {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self { show, hidden } = self.clone();
        if hidden.is_empty() {
            return show.serialize(serializer);
        }
        Whole { show, hidden }.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Flowchart {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Either;

        impl<'de> de::Visitor<'de> for Either {
            type Value = Flowchart;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("`off`, `visited`, `full` or an object with `show`")
            }

            fn visit_str<E: de::Error>(self, word: &str) -> Result<Flowchart, E> {
                let show = FlowchartView::deserialize(de::value::StrDeserializer::new(word))?;
                Ok(Flowchart {
                    show,
                    hidden: Vec::new(),
                })
            }

            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Flowchart, A::Error> {
                let Whole { show, hidden } = Whole::deserialize(MapAccessDeserializer::new(map))?;
                Ok(Flowchart { show, hidden })
            }
        }

        deserializer.deserialize_any(Either)
    }
}

/// A stretch of the story that the gallery plays again, once the player has
/// read it to its end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    /// What the gallery calls it.
    pub title: String,
    /// The scene it is in.
    pub scene: String,
    /// The label it starts at.
    pub first: String,
    /// The label it is over with; the first one when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<String>,
    /// What the story's variables are as it starts, where that is not what a new
    /// game has.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variables: BTreeMap<String, Value>,
}

impl Replay {
    /// The label it starts at.
    pub fn start(&self) -> NodeId {
        NodeId::new(&self.scene, &self.first)
    }

    /// The label it is over with.
    pub fn end(&self) -> NodeId {
        NodeId::new(&self.scene, self.last.as_ref().unwrap_or(&self.first))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flowchart_is_a_word_or_an_object() {
        let read = |text: &str| serde_json::from_str::<Flowchart>(text);
        assert_eq!(read(r#""off""#).unwrap(), Flowchart::default());
        let full = read(r#""full""#).unwrap();
        assert!(full.is_on() && full.hidden.is_empty());
        assert_eq!(serde_json::to_string(&full).unwrap(), r#""full""#);
        let text = r#"{"show":"visited","hidden":["a#b"]}"#;
        let some = read(text).unwrap();
        assert!(some.hides(&NodeId::new("a", "b")) && !some.hides(&NodeId::new("a", "c")));
        assert_eq!(serde_json::to_string(&some).unwrap(), text);
        for wrong in ["true", r#""all""#, "{}", r#"{"show":"full","hide":[]}"#] {
            assert!(read(wrong).is_err(), "{wrong}");
        }
        let error = read("3").unwrap_err().to_string();
        assert!(error.contains("expected `off`"), "{error}");
    }
}
