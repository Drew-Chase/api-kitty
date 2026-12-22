use kitten_spec::{Document, OpenApiVersion, Pointer};
use serde_json::{Value, json};

use super::{Edited, Refusal, accept, keywords_at, version_of};
use crate::screens::schema_editor::model::kind::{Kind, Schema, is_nullable, kind_of, written_types};
use crate::screens::schema_editor::model::link::link_to;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewType {
    Kind(Kind),
    Link(String),
}

impl NewType {
    pub fn schema(&self) -> Value {
        match self {
            Self::Kind(Kind::Array) => json!({ "type": "array", "items": { "type": "string" } }),
            Self::Kind(kind) => json!({ "type": kind.name() }),
            Self::Link(name) => json!({ "$ref": link_to(name) }),
        }
    }
}

const STRING_LIMITS: [&str; 3] = ["minLength", "maxLength", "pattern"];
const NUMBER_LIMITS: [&str; 5] = [
    "minimum",
    "maximum",
    "exclusiveMinimum",
    "exclusiveMaximum",
    "multipleOf",
];
const ARRAY_PARTS: [&str; 4] = ["items", "minItems", "maxItems", "uniqueItems"];
const OBJECT_PARTS: [&str; 5] = [
    "properties",
    "required",
    "additionalProperties",
    "minProperties",
    "maxProperties",
];

pub fn change_type(spec: &mut Document, at: &Pointer, seen: &Value, wanted: &NewType) -> Edited<()> {
    let version = version_of(spec);
    let current = accept!(keywords_at(spec, at));
    let is_same = |keyword| current.get(keyword) == seen.get(keyword);
    if !is_same("type") || !is_same("$ref") {
        return Ok(Err(Refusal::Outdated));
    }
    if let NewType::Link(name) = wanted {
        let target = Pointer::root().child("components").child("schemas").child(name);
        if spec.get(&target).is_none() {
            return Ok(Err(Refusal::Gone));
        }
    }
    let changed = match wanted {
        NewType::Kind(kind) if kind_of(current) == Some(*kind) => return Ok(Ok(())),
        NewType::Kind(kind) => with_kind(current, *kind, version),
        NewType::Link(name) => with_link(current, name),
    };
    spec.set(at, Value::Object(changed))?;
    Ok(Ok(()))
}

fn with_kind(current: &Schema, kind: Kind, version: OpenApiVersion) -> Schema {
    let mut schema = current.clone();
    let was_link = schema.shift_remove("$ref").is_some();
    remove_unusable(&mut schema, Some(kind));
    let is_nullable = version == OpenApiVersion::V3_1 && is_nullable(current, version);
    let is_list = matches!(current.get("type"), Some(Value::Array(_)));
    let value = match (is_nullable, is_list && written_types(current).len() == 1) {
        (true, _) => json!([kind.name(), "null"]),
        (false, true) => json!([kind.name()]),
        (false, false) => json!(kind.name()),
    };
    if was_link || !schema.contains_key("type") {
        schema.shift_insert(0, "type".to_owned(), value);
    } else {
        schema.insert("type".to_owned(), value);
    }
    if kind == Kind::Array && !schema.contains_key("items") {
        schema.insert("items".to_owned(), json!({ "type": "string" }));
    }
    schema
}

fn with_link(current: &Schema, name: &str) -> Schema {
    let mut schema = current.clone();
    let reference = Value::String(link_to(name));
    if schema.contains_key("$ref") {
        schema.insert("$ref".to_owned(), reference);
        return schema;
    }
    remove_unusable(&mut schema, None);
    schema.shift_remove("type");
    schema.shift_remove("nullable");
    schema.shift_insert(0, "$ref".to_owned(), reference);
    schema
}

fn remove_unusable(schema: &mut Schema, kind: Option<Kind>) {
    let is_number = matches!(kind, Some(Kind::Integer | Kind::Number));
    let groups: [(&[&str], bool); 4] = [
        (&STRING_LIMITS, kind == Some(Kind::String)),
        (&NUMBER_LIMITS, is_number),
        (&ARRAY_PARTS, kind == Some(Kind::Array)),
        (&OBJECT_PARTS, kind == Some(Kind::Object)),
    ];
    let unusable = groups.into_iter().filter(|(_, is_usable)| !is_usable);
    for keyword in unusable.flat_map(|(keywords, _)| keywords) {
        schema.shift_remove(*keyword);
    }
    schema.shift_remove("format");
    let fits = |value: &Value| value.is_null() || kind.is_some_and(|kind| kind.accepts(value));
    if schema.get("default").is_some_and(|value| !fits(value)) {
        schema.shift_remove("default");
    }
    let allowed = schema.get("enum").and_then(Value::as_array);
    if allowed.is_some_and(|values| !values.iter().all(fits)) {
        schema.shift_remove("enum");
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/edit/kinds.rs"]
mod tests;
