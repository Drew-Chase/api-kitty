use serde_json::Value;

use crate::json::{Kind, declared_types, shorten};
use crate::refs;

const MAX_DEPTH: usize = 4;
const MAX_ALTERNATIVES: usize = 4;

pub fn type_label(root: &Value, schema: &Value) -> String {
    label(root, schema, MAX_DEPTH)
}

fn label(root: &Value, schema: &Value, depth: usize) -> String {
    let Some(depth) = depth.checked_sub(1) else {
        return "...".to_owned();
    };
    if schema == &Value::Bool(false) {
        return "never".to_owned();
    }
    if let Some(reference) = refs::reference_of(schema) {
        return shorten(&refs::name_of(reference));
    }
    let base = composed_label(root, schema, depth).unwrap_or_else(|| typed_label(root, schema, depth));
    let nullable = schema.get("nullable") == Some(&Value::Bool(true));
    match nullable {
        true => format!("{base} | null"),
        false => base,
    }
}

fn composed_label(root: &Value, schema: &Value, depth: usize) -> Option<String> {
    for keyword in ["oneOf", "anyOf"] {
        if let Some(Value::Array(members)) = schema.get(keyword) {
            return Some(join(root, members.iter(), " | ", depth));
        }
    }
    let Some(Value::Array(members)) = schema.get("allOf") else {
        return None;
    };
    let mut references = members.iter().filter(|member| refs::reference_of(member).is_some());
    match (references.next(), references.next()) {
        (Some(only), None) => Some(label(root, only, depth)),
        _ => Some(join(root, members.iter(), " & ", depth)),
    }
}

fn join<'a>(root: &Value, members: impl Iterator<Item = &'a Value>, separator: &str, depth: usize) -> String {
    let mut labels: Vec<String> = Vec::new();
    for member in members {
        let next = label(root, member, depth);
        if labels.contains(&next) {
            continue;
        }
        if labels.len() == MAX_ALTERNATIVES {
            labels.push("...".to_owned());
            break;
        }
        labels.push(next);
    }
    match labels.is_empty() {
        true => "any".to_owned(),
        false => labels.join(separator),
    }
}

fn typed_label(root: &Value, schema: &Value, depth: usize) -> String {
    let types = declared_types(schema);
    if types.is_empty() {
        return inferred_label(root, schema, depth);
    }
    let labels: Vec<String> = types
        .iter()
        .take(MAX_ALTERNATIVES)
        .map(|name| single_label(root, schema, name, depth))
        .collect();
    labels.join(" | ")
}

fn single_label(root: &Value, schema: &Value, type_name: &str, depth: usize) -> String {
    if type_name == "array" {
        return array_label(root, schema, depth);
    }
    match schema.get("format").and_then(Value::as_str) {
        Some(format) if type_name != "null" => {
            format!("{} ({})", shorten(type_name), shorten(format))
        }
        _ => shorten(type_name),
    }
}

fn array_label(root: &Value, schema: &Value, depth: usize) -> String {
    match schema.get("items") {
        Some(items) if items.is_object() => {
            let item = label(root, items, depth);
            match item.contains(' ') {
                true => format!("({item})[]"),
                false => format!("{item}[]"),
            }
        }
        _ => "array".to_owned(),
    }
}

fn inferred_label(root: &Value, schema: &Value, depth: usize) -> String {
    if schema.get("properties").is_some() || schema.get("additionalProperties").is_some() {
        return "object".to_owned();
    }
    if schema.get("items").is_some() {
        return array_label(root, schema, depth);
    }
    let fixed = schema
        .get("const")
        .or_else(|| schema.get("enum").and_then(|values| values.get(0)));
    match fixed.map(Kind::of) {
        Some(Kind::Null) => "null",
        Some(Kind::Boolean) => "boolean",
        Some(Kind::Integer) => "integer",
        Some(Kind::Number) => "number",
        Some(Kind::String) => "string",
        Some(Kind::Array) => "array",
        Some(Kind::Object) => "object",
        None => "any",
    }
    .to_owned()
}

#[cfg(test)]
#[path = "../tests/type_label.rs"]
mod tests;
