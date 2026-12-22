use kitten_spec::{Document, OpenApiVersion, Pointer};
use serde_json::{Value, json};

use super::{Edited, Refusal, accept, keywords_at, version_of};
use crate::screens::schema_editor::model::kind::{is_nullable, written_types};

#[derive(Clone, Debug, PartialEq)]
pub struct Keyword {
    pub schema: Pointer,
    pub name: &'static str,
    pub seen: Option<Value>,
}

pub fn set_keyword(spec: &mut Document, keyword: &Keyword, value: Option<Value>) -> Edited<()> {
    let schema = accept!(keywords_at(spec, &keyword.schema));
    let current = schema.get(keyword.name);
    if current == value.as_ref() {
        return Ok(Ok(()));
    }
    if current != keyword.seen.as_ref() {
        return Ok(Err(Refusal::Outdated));
    }
    let at = keyword.schema.child(keyword.name);
    match value {
        Some(value) => spec.set(&at, value)?,
        None => spec.remove(&at)?,
    }
    Ok(Ok(()))
}

pub fn set_flag(spec: &mut Document, keyword: &Keyword, on: bool) -> Edited<()> {
    set_keyword(spec, keyword, on.then_some(Value::Bool(true)))
}

pub fn set_nullable(spec: &mut Document, at: &Pointer, on: bool) -> Edited<()> {
    let version = version_of(spec);
    let schema = accept!(keywords_at(spec, at));
    if is_nullable(schema, version) == on {
        return Ok(Ok(()));
    }
    if version == OpenApiVersion::V3_0 {
        let keyword = Keyword {
            schema: at.clone(),
            name: "nullable",
            seen: schema.get("nullable").cloned(),
        };
        return set_flag(spec, &keyword, on);
    }
    let mut types: Vec<&str> = written_types(schema);
    types.retain(|name| *name != "null");
    if types.is_empty() {
        return Ok(Err(Refusal::Outdated));
    }
    let value = match (on, types.as_slice()) {
        (false, [only]) => json!(only),
        (false, several) => json!(several),
        (true, types) => json!([types, &["null"]].concat()),
    };
    let nulls = null_position(schema.get("enum"));
    spec.set(&at.child("type"), value)?;
    match (on, nulls) {
        (true, NullPosition::Missing) => spec.set(&at.child("enum").child("-"), Value::Null)?,
        (false, NullPosition::At(index)) => spec.remove(&at.child("enum").child(index))?,
        _ => {}
    }
    Ok(Ok(()))
}

enum NullPosition {
    NoList,
    Missing,
    At(usize),
}

fn null_position(allowed: Option<&Value>) -> NullPosition {
    let Some(values) = allowed.and_then(Value::as_array) else {
        return NullPosition::NoList;
    };
    let index = values.iter().position(Value::is_null);
    index.map_or(NullPosition::Missing, NullPosition::At)
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/edit/keywords.rs"]
mod tests;
