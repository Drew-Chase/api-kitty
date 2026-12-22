use kitten_spec::OpenApiVersion;
use serde_json::Value;

use super::clip;
use super::kind::{Kind, Schema, Shape, combinations, has_flag, is_nullable, kind_of};
use super::label::type_label;
use super::link::{linked_schema, short_name};
use super::value::text_of;

const MOST_VALUES: usize = 12;

pub fn summary(schema: &Value, version: OpenApiVersion) -> String {
    let text = match Shape::of(schema) {
        Shape::Link(reference) => describe_link(reference),
        Shape::Fixed(true) => "Accepts any value".to_owned(),
        Shape::Fixed(false) => "Accepts no value".to_owned(),
        Shape::Unreadable => "Fix this in the source view".to_owned(),
        Shape::Described(schema) => describe(schema, version),
    };
    clip(&text)
}

fn describe_link(reference: &str) -> String {
    match linked_schema(reference) {
        Some(name) => format!("Uses the shared {name} schema"),
        None if reference.starts_with('#') => format!("Uses {}", short_name(reference)),
        None => "Uses a schema from another file".to_owned(),
    }
}

fn describe(schema: &Schema, version: OpenApiVersion) -> String {
    let facts = facts(schema, version);
    if facts.is_empty() {
        let description = schema.get("description").and_then(Value::as_str);
        return description.unwrap_or_default().replace(['\n', '\r'], " ");
    }
    facts.join(", ")
}

fn facts(schema: &Schema, version: OpenApiVersion) -> Vec<String> {
    let mut facts = Vec::new();
    if let Some(Value::Array(values)) = schema.get("enum") {
        facts.extend(values.iter().take(MOST_VALUES).map(|value| clip(&text_of(value))));
    }
    for (_, members) in combinations(schema) {
        facts.extend(members.iter().take(MOST_VALUES).map(type_label));
    }
    let words = [
        (has_flag(schema, "readOnly"), "read only"),
        (has_flag(schema, "writeOnly"), "write only"),
        (has_flag(schema, "deprecated"), "deprecated"),
        (is_nullable(schema, version), "can be null"),
    ];
    let words = words.into_iter().filter(|(applies, _)| *applies);
    let words = words.map(|(_, word)| word.to_owned());
    let words = words.chain(limits(schema)).chain(default(schema));
    let starts_the_line = facts.is_empty();
    facts.extend(words.enumerate().map(|(index, word)| {
        if index == 0 && starts_the_line {
            capitalized(&word)
        } else {
            word
        }
    }));
    if let Some(pattern) = schema.get("pattern").and_then(Value::as_str) {
        facts.push(clip(pattern));
    }
    facts
}

fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    }
}

fn default(schema: &Schema) -> Option<String> {
    let value = schema.get("default")?;
    let is_plain = !value.is_object() && !value.is_array();
    is_plain.then(|| format!("default {}", text_of(value)))
}

fn limits(schema: &Schema) -> Option<String> {
    let (lowest, highest, unit) = match kind_of(schema)? {
        Kind::String => ("minLength", "maxLength", " character"),
        Kind::Array => ("minItems", "maxItems", " item"),
        Kind::Integer | Kind::Number => ("minimum", "maximum", ""),
        Kind::Object | Kind::Boolean => return None,
    };
    let limit = |keyword: &str| schema.get(keyword).filter(|value| value.is_number());
    let counted = |value: &Value| {
        let plural = if unit.is_empty() || value.as_u64() == Some(1) {
            ""
        } else {
            "s"
        };
        format!("{value}{unit}{plural}")
    };
    match (limit(lowest), limit(highest)) {
        (Some(lowest), Some(highest)) => Some(format!("{lowest} to {}", counted(highest))),
        (Some(lowest), None) => Some(format!("at least {}", counted(lowest))),
        (None, Some(highest)) => Some(format!("up to {}", counted(highest))),
        (None, None) => None,
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/summary.rs"]
mod tests;
