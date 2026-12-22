use serde_json::{Number, Value};

use super::kind::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Text,
    Count,
    Integer,
    Number,
    Boolean,
}

impl Entry {
    pub fn for_kind(kind: Option<Kind>) -> Self {
        match kind {
            Some(Kind::Integer) => Self::Integer,
            Some(Kind::Number) => Self::Number,
            Some(Kind::Boolean) => Self::Boolean,
            _ => Self::Text,
        }
    }

    pub fn read(self, text: &str) -> Result<Value, &'static str> {
        if self == Self::Text {
            return Ok(Value::String(text.to_owned()));
        }
        let text = text.trim();
        let number = || serde_json::from_str::<Number>(text).ok();
        let (value, problem) = match self {
            Self::Text => (None, ""),
            Self::Count => (
                number().filter(Number::is_u64).map(Value::Number),
                "Enter a whole number, 0 or more.",
            ),
            Self::Integer => (
                number()
                    .filter(|number| number.is_i64() || number.is_u64())
                    .map(Value::Number),
                "Enter a whole number.",
            ),
            Self::Number => (number().map(Value::Number), "Enter a number, such as 1.5."),
            Self::Boolean => (text.parse().ok().map(Value::Bool), "Enter true or false."),
        };
        value.ok_or(problem)
    }

    pub fn can_show(self, value: &Value) -> bool {
        match self {
            Self::Text => value.is_string(),
            Self::Count => value.is_u64(),
            Self::Integer | Self::Number => value.is_number(),
            Self::Boolean => value.is_boolean(),
        }
    }
}

pub fn text_of(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/value.rs"]
mod tests;
