use kitten_spec::{Document, Parameter, ParameterLocation};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    Single,
    List,
    Object,
}

struct Style {
    name: String,
    explode: bool,
}

pub(super) fn value_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(items) if items.iter().all(is_plain) => items.iter().map(value_text).collect::<Vec<_>>().join(","),
        other => other.to_string(),
    }
}

fn is_plain(value: &Value) -> bool {
    match value {
        Value::Array(_) | Value::Object(_) => false,
        Value::String(text) => !text.contains(','),
        _ => true,
    }
}

pub(super) fn query_pairs(spec: &Document, parameter: &Parameter, value: &str) -> Vec<(String, String)> {
    let style = style_of(spec, parameter);
    let name = parameter.name.clone();
    match shape_of(spec, parameter) {
        Shape::Single => vec![(name, value.to_owned())],
        Shape::List => list_pairs(name, list_items(value), &style),
        Shape::Object => match object_entries(value) {
            Some(entries) => object_pairs(name, entries, &style),
            None => vec![(name, value.to_owned())],
        },
    }
}

fn list_pairs(name: String, items: Vec<String>, style: &Style) -> Vec<(String, String)> {
    if style.explode {
        return items.into_iter().map(|item| (name.clone(), item)).collect();
    }
    let separator = match style.name.as_str() {
        "spaceDelimited" => " ",
        "pipeDelimited" => "|",
        _ => ",",
    };
    vec![(name, items.join(separator))]
}

fn object_pairs(name: String, entries: Vec<(String, String)>, style: &Style) -> Vec<(String, String)> {
    if style.name == "deepObject" {
        let nested = |(key, value)| (format!("{name}[{key}]"), value);
        return entries.into_iter().map(nested).collect();
    }
    if style.explode {
        return entries;
    }
    vec![(name, joined_entries(entries, ","))]
}

pub(super) fn simple_value(spec: &Document, parameter: &Parameter, value: &str) -> String {
    match shape_of(spec, parameter) {
        Shape::Single => value.to_owned(),
        Shape::List => list_items(value).join(","),
        Shape::Object => {
            let separator = if style_of(spec, parameter).explode { "=" } else { "," };
            object_entries(value).map_or_else(|| value.to_owned(), |entries| joined_entries(entries, separator))
        }
    }
}

fn joined_entries(entries: Vec<(String, String)>, separator: &str) -> String {
    let joined = entries
        .into_iter()
        .map(|(key, value)| format!("{key}{separator}{value}"));
    joined.collect::<Vec<_>>().join(",")
}

fn list_items(value: &str) -> Vec<String> {
    if let Ok(items) = serde_json::from_str::<Vec<Value>>(value) {
        return items.iter().map(value_text).collect();
    }
    let items = value.split(',').map(str::trim).filter(|item| !item.is_empty());
    items.map(str::to_owned).collect()
}

fn object_entries(value: &str) -> Option<Vec<(String, String)>> {
    let entries: serde_json::Map<String, Value> = serde_json::from_str(value).ok()?;
    Some(
        entries
            .iter()
            .map(|(key, value)| (key.clone(), value_text(value)))
            .collect(),
    )
}

fn shape_of(spec: &Document, parameter: &Parameter) -> Shape {
    let schema = parameter.pointer.child("schema");
    let Some((_, schema)) = spec.resolve(&schema) else {
        return Shape::Single;
    };
    let is_type = |wanted: &str| match schema.get("type") {
        Some(Value::String(name)) => name == wanted,
        Some(Value::Array(names)) => names.iter().any(|name| name == wanted),
        _ => false,
    };
    if is_type("array") {
        Shape::List
    } else if is_type("object") {
        Shape::Object
    } else {
        Shape::Single
    }
}

fn style_of(spec: &Document, parameter: &Parameter) -> Style {
    let written = spec.get(&parameter.pointer);
    let default_name = match parameter.location {
        ParameterLocation::Query | ParameterLocation::Cookie => "form",
        ParameterLocation::Path | ParameterLocation::Header => "simple",
    };
    let name = written
        .and_then(|parameter| parameter.get("style")?.as_str())
        .unwrap_or(default_name);
    let explode = written
        .and_then(|parameter| parameter.get("explode")?.as_bool())
        .unwrap_or(name == "form");
    Style {
        name: name.to_owned(),
        explode,
    }
}

#[cfg(test)]
#[path = "../../tests/request/parameters.rs"]
mod tests;
