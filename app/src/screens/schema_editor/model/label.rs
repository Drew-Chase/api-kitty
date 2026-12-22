use serde_json::Value;

use super::clip;
use super::kind::{Schema, Shape, combinations, value_types};
use super::link::short_name;

const DEEPEST: usize = 4;

pub fn type_label(schema: &Value) -> String {
    clip(&label(schema, DEEPEST))
}

fn label(schema: &Value, depth: usize) -> String {
    match Shape::of(schema) {
        Shape::Link(reference) => short_name(reference),
        Shape::Fixed(true) => "anything".to_owned(),
        Shape::Fixed(false) => "nothing".to_owned(),
        Shape::Unreadable => "not a schema".to_owned(),
        Shape::Described(schema) => described(schema, depth),
    }
}

fn described(schema: &Schema, depth: usize) -> String {
    if schema.contains_key("enum") {
        return "enum".to_owned();
    }
    let types = value_types(schema);
    match types.as_slice() {
        ["array"] => array(schema, depth),
        [only] => formatted(schema, only),
        [] => untyped(schema, depth),
        several => several.join(" or "),
    }
}

fn formatted(schema: &Schema, type_name: &str) -> String {
    let format = schema.get("format").and_then(Value::as_str);
    match format {
        Some(format) if type_name == "string" && !format.is_empty() => format.to_owned(),
        _ => type_name.to_owned(),
    }
}

fn array(schema: &Schema, depth: usize) -> String {
    match (schema.get("items"), depth.checked_sub(1)) {
        (Some(items), Some(depth)) => format!("array of {}", label(items, depth)),
        _ => "array".to_owned(),
    }
}

fn untyped(schema: &Schema, depth: usize) -> String {
    if let Some((combination, _)) = combinations(schema).next() {
        return combination.title().to_owned();
    }
    if schema.contains_key("properties") {
        return "object".to_owned();
    }
    if schema.contains_key("items") {
        return array(schema, depth);
    }
    if schema.contains_key("const") {
        return "one value".to_owned();
    }
    "any type".to_owned()
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/label.rs"]
mod tests;
