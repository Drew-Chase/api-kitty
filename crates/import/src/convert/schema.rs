use std::collections::HashMap;

use serde_json::{Map, Value, json};

pub(crate) const MAX_DEPTH: usize = 48;

pub(crate) fn depth(value: &Value) -> usize {
    match value {
        Value::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        Value::Object(fields) => 1 + fields.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

pub(crate) fn infer(samples: &[&Value]) -> Value {
    let mut types: Vec<&str> = Vec::new();
    for sample in samples {
        let name = type_name(sample);
        if !types.contains(&name) {
            types.push(name);
        }
    }
    if types.contains(&"number") {
        types.retain(|name| *name != "integer");
    }
    types.sort_by_key(|name| *name == "null");
    if types.is_empty() || types == ["null"] {
        return json!({});
    }
    let mut schema = Map::new();
    schema.insert(
        "type".into(),
        match types.as_slice() {
            [only] => json!(only),
            several => json!(several),
        },
    );
    if types.contains(&"object") {
        schema.insert("properties".into(), properties(samples));
    }
    if types.contains(&"array") {
        let items: Vec<&Value> = samples
            .iter()
            .filter_map(|sample| sample.as_array())
            .flatten()
            .collect();
        schema.insert("items".into(), infer(&items));
    }
    Value::Object(schema)
}

fn properties(samples: &[&Value]) -> Value {
    let mut positions: HashMap<&str, usize> = HashMap::new();
    let mut grouped: Vec<(&str, Vec<&Value>)> = Vec::new();
    for (name, value) in samples.iter().filter_map(|sample| sample.as_object()).flatten() {
        let position = *positions.entry(name).or_insert_with(|| {
            grouped.push((name, Vec::new()));
            grouped.len() - 1
        });
        grouped[position].1.push(value);
    }
    let named = grouped
        .into_iter()
        .map(|(name, values)| (name.to_owned(), infer(&values)));
    Value::Object(named.collect())
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(number) if number.is_f64() => "number",
        Value::Number(_) => "integer",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
#[path = "../../tests/convert/schema.rs"]
mod tests;
