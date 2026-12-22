//! The values story variables and safe expressions hold.

use std::fmt;

use serde::{Deserialize, Serialize};

/// The static type of a [`Value`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ValueType {
    /// `true` or `false`.
    Bool,
    /// A 64-bit signed integer.
    Int,
    /// A finite 64-bit float.
    Float,
    /// Text.
    String,
    /// A list of values.
    List,
}

impl ValueType {
    /// The name used in schemas and messages.
    pub fn as_str(self) -> &'static str {
        match self {
            ValueType::Bool => "bool",
            ValueType::Int => "int",
            ValueType::Float => "float",
            ValueType::String => "string",
            ValueType::List => "list",
        }
    }

    /// Whether arithmetic applies.
    pub fn is_numeric(self) -> bool {
        matches!(self, ValueType::Int | ValueType::Float)
    }

    /// Whether a value of type `from` can be stored where `self` is declared.
    /// An `int` widens to a `float`; nothing else converts.
    pub fn accepts(self, from: ValueType) -> bool {
        self == from || (self == ValueType::Float && from == ValueType::Int)
    }
}

impl fmt::Display for ValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A story value. Serializes as the plain JSON value it stands for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    /// A boolean.
    Bool(bool),
    /// An integer.
    Int(i64),
    /// A finite float.
    Float(f64),
    /// A string.
    String(String),
    /// A list.
    List(Vec<Value>),
}

impl Value {
    /// The value's type.
    pub fn value_type(&self) -> ValueType {
        match self {
            Value::Bool(_) => ValueType::Bool,
            Value::Int(_) => ValueType::Int,
            Value::Float(_) => ValueType::Float,
            Value::String(_) => ValueType::String,
            Value::List(_) => ValueType::List,
        }
    }

    /// The value converted for storage in a `target` variable, or `None` when
    /// `target` does not accept it. A whole float is accepted by an `int`
    /// because JavaScript hosts do not tell `2` from `2.0`.
    pub fn coerce(self, target: ValueType) -> Option<Value> {
        match (self, target) {
            (Value::Int(i), ValueType::Float) => Some(Value::Float(i as f64)),
            (Value::Float(f), ValueType::Int)
                if f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_992.0 =>
            {
                Some(Value::Int(f as i64))
            }
            (value, target) => (value.value_type() == target).then_some(value),
        }
    }
}

/// How a value reads inside dialogue: strings without quotes, lists separated by commas.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Bool(b) => write!(f, "{b}"),
            Value::Int(i) => write!(f, "{i}"),
            Value::Float(x) => write!(f, "{x}"),
            Value::String(s) => f.write_str(s),
            Value::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{item}")?;
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_round_trips_keep_the_type() {
        for json in ["true", "3", "3.0", "\"a\"", "[1,\"b\",false]"] {
            let value: Value = serde_json::from_str(json).unwrap();
            assert_eq!(serde_json::to_string(&value).unwrap(), json);
        }
    }

    #[test]
    fn coercion_widens_ints_and_accepts_whole_floats() {
        assert_eq!(
            Value::Int(2).coerce(ValueType::Float),
            Some(Value::Float(2.0))
        );
        assert_eq!(
            Value::Float(2.0).coerce(ValueType::Int),
            Some(Value::Int(2))
        );
        assert_eq!(Value::Float(2.5).coerce(ValueType::Int), None);
        assert_eq!(Value::Bool(true).coerce(ValueType::Int), None);
    }
}
