use kitten_spec::{Document, Pointer};
use serde_json::Value;

use super::{Edited, Refusal, accept, keywords_at, list_at, positions, remove_from_list};
use crate::screens::schema_editor::model::value::text_of;

const ALLOWED: &str = "enum";

pub fn add_allowed_value(spec: &mut Document, at: &Pointer, value: Value) -> Edited<()> {
    let values = accept!(keywords_at(spec, at).and_then(|schema| list_at(schema, ALLOWED)));
    if values.contains(&value) {
        return Ok(Err(Refusal::ValueExists(text_of(&value))));
    }
    spec.set(&at.child(ALLOWED).child("-"), value)?;
    Ok(Ok(()))
}

pub fn remove_allowed_value(spec: &mut Document, at: &Pointer, value: &Value) -> Edited<()> {
    let values = accept!(keywords_at(spec, at).and_then(|schema| list_at(schema, ALLOWED)));
    let unwanted: Vec<usize> = positions(values, |known| known == value).collect();
    let count = values.len();
    remove_from_list(spec, &at.child(ALLOWED), count, unwanted.into_iter())?;
    Ok(Ok(()))
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/edit/values.rs"]
mod tests;
