use kitten_spec::{Document, Pointer, SpecError};
use serde_json::Value;

use super::{Edited, NewType, Refusal, accept};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deletion {
    Deleted,
    StillUsed(usize),
}

pub fn schema_pointer(name: &str) -> Pointer {
    schemas().child(name)
}

fn schemas() -> Pointer {
    Pointer::root().child("components").child("schemas")
}

pub fn add_schema(spec: &mut Document, name: &str, new_type: &NewType) -> Edited<String> {
    let name = accept!(checked_name(name));
    let at = schema_pointer(name);
    if spec.get(&at).is_some() {
        return Ok(Err(Refusal::SchemaExists(name.to_owned())));
    }
    spec.set(&at, new_type.schema())?;
    Ok(Ok(name.to_owned()))
}

pub fn rename_schema(spec: &mut Document, from: &str, to: &str) -> Edited<String> {
    let to = accept!(checked_name(to));
    match spec.rename_schema(from, to) {
        Ok(()) => Ok(Ok(to.to_owned())),
        Err(SpecError::NotFound(_)) => Ok(Err(Refusal::Gone)),
        Err(SpecError::AlreadyExists(_)) => Ok(Err(Refusal::SchemaExists(to.to_owned()))),
        Err(SpecError::InvalidSchemaName(_)) => Ok(Err(Refusal::BadSchemaName)),
        Err(error) => Err(error),
    }
}

pub fn delete_schema(spec: &mut Document, name: &str, even_if_used: bool) -> Edited<Deletion> {
    let at = schema_pointer(name);
    if spec.get(&at).is_none() {
        return Ok(Err(Refusal::Gone));
    }
    if !even_if_used {
        let usages = spec.usages_of(&at);
        let count = usages.iter().filter(|usage| !usage.starts_with(&at)).count();
        if count > 0 {
            return Ok(Ok(Deletion::StillUsed(count)));
        }
    }
    let list = schemas();
    if entries(spec, &list) > 1 {
        spec.remove(&at)?;
    } else if entries(spec, &Pointer::root().child("components")) > 1 {
        spec.remove(&list)?;
    } else {
        spec.remove(&Pointer::root().child("components"))?;
    }
    Ok(Ok(Deletion::Deleted))
}

fn entries(spec: &Document, at: &Pointer) -> usize {
    let value = spec.get(at).and_then(Value::as_object);
    value.map_or(0, |entries| entries.len())
}

fn checked_name(name: &str) -> Result<&str, Refusal> {
    let name = name.trim();
    let is_allowed = |character: char| character.is_ascii_alphanumeric() || "._-".contains(character);
    if name.is_empty() {
        Err(Refusal::NoName)
    } else if name.chars().all(is_allowed) {
        Ok(name)
    } else {
        Err(Refusal::BadSchemaName)
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/edit/schemas.rs"]
mod tests;
