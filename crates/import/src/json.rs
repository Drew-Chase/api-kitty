use std::path::Path;

use kitten_spec::{Format, SpecError, parse_value};
use serde_json::Value;

use crate::ImportError;

pub(crate) fn yaml(path: &Path, text: &str) -> Result<Value, ImportError> {
    parse_value(text, Format::Yaml).map_err(|error| malformed(path, error))
}

fn malformed(path: &Path, error: SpecError) -> ImportError {
    let message = match error {
        SpecError::Syntax { line, message } => format!("line {line}: {message}"),
        other => other.to_string(),
    };
    ImportError::Malformed {
        path: path.to_owned(),
        message,
    }
}

pub(crate) fn text(value: &Value, name: &str) -> String {
    value.get(name).map(scalar).unwrap_or_default()
}

pub(crate) fn optional_text(value: &Value, name: &str) -> Option<String> {
    let found = value.get(name)?;
    let text = found.get("content").map_or_else(|| scalar(found), scalar);
    (!text.trim().is_empty()).then_some(text)
}

pub(crate) fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(_) | Value::Bool(_) => value.to_string(),
        _ => String::new(),
    }
}

pub(crate) fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value.get(name).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub(crate) fn flag(value: &Value, name: &str) -> bool {
    value.get(name).and_then(Value::as_bool).unwrap_or(false)
}

pub(crate) fn leaves(value: &Value) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for (name, value) in value.as_object().into_iter().flatten() {
        match value {
            Value::Object(_) => found.extend(leaves(value)),
            Value::Array(_) => {}
            _ => found.push((name.clone(), scalar(value))),
        }
    }
    found
}

pub(crate) fn variables_in(value: &Value) -> Vec<(String, String)> {
    let mut found = Vec::new();
    add_variables("", value, &mut found);
    found
}

fn add_variables(name: &str, value: &Value, found: &mut Vec<(String, String)>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                let name = if name.is_empty() {
                    key.clone()
                } else {
                    format!("{name}.{key}")
                };
                add_variables(&name, value, found);
            }
        }
        Value::Array(_) => found.push((name.to_owned(), value.to_string())),
        _ => found.push((name.to_owned(), scalar(value))),
    }
}
