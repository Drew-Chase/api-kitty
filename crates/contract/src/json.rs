use std::cmp::Ordering;
use std::fmt::Write;

use serde_json::{Number, Value};

const MAX_SHOWN_CHARACTERS: usize = 60;
const MAX_COMPARED_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Null,
    Boolean,
    Integer,
    Number,
    String,
    Array,
    Object,
}

impl Kind {
    pub(crate) fn of(value: &Value) -> Kind {
        match value {
            Value::Null => Kind::Null,
            Value::Bool(_) => Kind::Boolean,
            Value::Number(number) if is_whole(number) => Kind::Integer,
            Value::Number(_) => Kind::Number,
            Value::String(_) => Kind::String,
            Value::Array(_) => Kind::Array,
            Value::Object(_) => Kind::Object,
        }
    }

    pub(crate) fn satisfies(self, type_name: &str) -> bool {
        match type_name {
            "null" => self == Kind::Null,
            "boolean" => self == Kind::Boolean,
            "integer" => self == Kind::Integer,
            "number" => matches!(self, Kind::Integer | Kind::Number),
            "string" => self == Kind::String,
            "array" => self == Kind::Array,
            "object" => self == Kind::Object,
            _ => true,
        }
    }

    pub(crate) fn description(self) -> &'static str {
        match self {
            Kind::Null => "null",
            Kind::Boolean => "true or false",
            Kind::Integer | Kind::Number => "a number",
            Kind::String => "text",
            Kind::Array => "a list",
            Kind::Object => "an object",
        }
    }
}

pub(crate) fn describe_type(type_name: &str) -> &str {
    match type_name {
        "null" => "null",
        "boolean" => "true or false",
        "integer" => "a whole number",
        "number" => "a number",
        "string" => "text",
        "array" => "a list",
        "object" => "an object",
        other => other,
    }
}

pub(crate) fn declared_types(schema: &Value) -> Vec<&str> {
    match schema.get("type") {
        Some(Value::String(name)) => vec![name.as_str()],
        Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn is_whole(number: &Number) -> bool {
    number.is_i64() || number.is_u64() || number.as_f64().is_some_and(|float| float.fract() == 0.0)
}

pub(crate) fn exact_integer(number: &Number) -> Option<i128> {
    number
        .as_i64()
        .map(i128::from)
        .or_else(|| number.as_u64().map(i128::from))
}

pub(crate) fn compare_numbers(left: &Number, right: &Number) -> Option<Ordering> {
    match (exact_integer(left), exact_integer(right)) {
        (Some(left), Some(right)) => Some(left.cmp(&right)),
        _ => left.as_f64()?.partial_cmp(&right.as_f64()?),
    }
}

pub(crate) fn equal(left: &Value, right: &Value) -> bool {
    equal_within(left, right, MAX_COMPARED_DEPTH)
}

fn equal_within(left: &Value, right: &Value, depth: usize) -> bool {
    let Some(depth) = depth.checked_sub(1) else {
        return false;
    };
    match (left, right) {
        (Value::Number(left), Value::Number(right)) => compare_numbers(left, right) == Some(Ordering::Equal),
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|(left, right)| equal_within(left, right, depth))
        }
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .all(|(key, value)| right.get(key).is_some_and(|other| equal_within(value, other, depth)))
        }
        _ => left == right,
    }
}

pub(crate) fn fingerprint(value: &Value) -> String {
    let mut text = String::new();
    write_fingerprint(value, MAX_COMPARED_DEPTH, &mut text);
    text
}

fn write_fingerprint(value: &Value, depth: usize, text: &mut String) {
    let Some(depth) = depth.checked_sub(1) else {
        return;
    };
    match value {
        Value::Number(number) => write_number(number, text),
        Value::Array(items) => {
            text.push('[');
            for item in items {
                write_fingerprint(item, depth, text);
                text.push(',');
            }
            text.push(']');
        }
        Value::Object(map) => {
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_by_key(|(key, _)| *key);
            text.push('{');
            for (key, item) in entries {
                let _ = write!(text, "{key:?}:");
                write_fingerprint(item, depth, text);
                text.push(',');
            }
            text.push('}');
        }
        Value::String(string) => {
            let _ = write!(text, "{string:?}");
        }
        other => {
            let _ = write!(text, "{other}");
        }
    }
}

fn write_number(number: &Number, text: &mut String) {
    let whole_float = number
        .as_f64()
        .filter(|float| float.fract() == 0.0 && float.abs() < 1e18);
    let _ = match (exact_integer(number), whole_float) {
        (Some(integer), _) => write!(text, "{integer}"),
        (None, Some(float)) => write!(text, "{}", float as i128),
        (None, None) => write!(text, "{number}"),
    };
}

pub(crate) fn shorten(text: &str) -> String {
    match text.char_indices().nth(MAX_SHOWN_CHARACTERS) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

pub(crate) fn show(value: &Value) -> String {
    match value {
        Value::Array(_) => "a list".to_owned(),
        Value::Object(_) => "an object".to_owned(),
        Value::String(text) => format!("\"{}\"", shorten(text)),
        other => shorten(&other.to_string()),
    }
}

pub(crate) fn count_nodes(value: &Value) -> usize {
    let mut pending = vec![value];
    let mut count = 0;
    while let Some(next) = pending.pop() {
        count += 1;
        match next {
            Value::Array(items) => pending.extend(items),
            Value::Object(map) => pending.extend(map.values()),
            _ => {}
        }
    }
    count
}

#[cfg(test)]
#[path = "../tests/json.rs"]
mod tests;
