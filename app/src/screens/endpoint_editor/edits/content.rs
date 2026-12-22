use kitten_spec::{Document, Pointer};
use serde_json::{Value, json};

use super::{EditResult, Outcome, entry_count, remove_entry, replace};
use crate::screens::endpoint_editor::place::{Part, Place, endpoint_at};
use crate::state::OperationKey;

pub const DEFAULT_CONTENT_TYPE: &str = "application/json";
const NOT_A_CONTENT_TYPE: &str = "Write a content type with a slash, such as application/json.";
const LAST_OF_BODY: &str = "A request body needs a content type. Remove the whole request body instead.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemaHolder {
    pub place: Place,
    pub content_type: Option<String>,
}

impl SchemaHolder {
    pub fn pointer(&self, spec: &Document) -> Option<Pointer> {
        let (owner, value) = spec.resolve(&self.place.written_at(spec)?)?;
        let content = value.get("content");
        if let Some(name) = &self.content_type {
            content?.get(name)?;
            return Some(owner.child("content").child(name).child("schema"));
        }
        let only_content = content
            .and_then(Value::as_object)
            .and_then(|content| content.keys().next());
        match only_content.filter(|_| value.get("schema").is_none()) {
            Some(name) => Some(owner.child("content").child(name).child("schema")),
            None => Some(owner.child("schema")),
        }
    }

    pub fn read<'a>(&self, spec: &'a Document) -> Option<&'a Value> {
        spec.get(&self.pointer(spec)?)
    }
}

pub fn set_schema(spec: &mut Document, holder: &SchemaHolder, before: Option<&Value>, after: Value) -> EditResult {
    match holder.pointer(spec) {
        Some(at) => replace(spec, &at, before, Some(after)),
        None => Ok(Outcome::Gone),
    }
}

pub fn add_body(spec: &mut Document, key: &OperationKey) -> EditResult {
    let Some(endpoint) = endpoint_at(spec, key) else {
        return Ok(Outcome::Gone);
    };
    let at = endpoint.child("requestBody");
    if spec.get(&at).is_some() {
        return Ok(Outcome::ChangedElsewhere);
    }
    let content = json!({ DEFAULT_CONTENT_TYPE: { "schema": { "type": "object" } } });
    spec.set(&at, json!({ "required": true, "content": content }))?;
    Ok(Outcome::Done)
}

pub fn remove_body(spec: &mut Document, key: &OperationKey) -> EditResult {
    match Place::new(key, Part::Body).written_at(spec) {
        Some(at) => {
            spec.remove(&at)?;
            Ok(Outcome::Done)
        }
        None => Ok(Outcome::Gone),
    }
}

pub fn add_type(spec: &mut Document, place: &Place, name: &str) -> EditResult {
    let Some(content) = place.field_at(spec, "content") else {
        return Ok(Outcome::Gone);
    };
    if !is_content_type(name) {
        return Outcome::refused(NOT_A_CONTENT_TYPE);
    }
    let at = content.child(name);
    if spec.get(&at).is_some() {
        return Outcome::refused(format!("{name} is already there."));
    }
    spec.set(&at, json!({ "schema": { "type": "object" } }))?;
    Ok(Outcome::Done)
}

pub fn remove_type(spec: &mut Document, place: &Place, name: &str) -> EditResult {
    let content = place.field_at(spec, "content");
    let Some(content) = content.filter(|content| spec.get(&content.child(name)).is_some()) else {
        return Ok(Outcome::Gone);
    };
    if place.part == Part::Body && entry_count(spec, &content) == 1 {
        return Outcome::refused(LAST_OF_BODY);
    }
    remove_entry(spec, &content.child(name))
}

fn is_content_type(name: &str) -> bool {
    let (kind, rest) = name.split_once('/').unwrap_or_default();
    let has_strange_characters = name.chars().any(char::is_control);
    !kind.trim().is_empty() && !rest.trim().is_empty() && !has_strange_characters
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/edits/content.rs"]
mod tests;
