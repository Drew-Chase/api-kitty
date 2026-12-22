use kitten_spec::{Document, Pointer, SpecError};
use serde_json::{Value, json};

use super::{Edited, NewType, Refusal, accept, keywords_at, list_at, positions, remove_from_list};
use crate::screens::schema_editor::model::link::encode;

const REQUIRED: &str = "required";
const PROPERTIES: &str = "properties";

#[derive(Clone, Debug, PartialEq)]
pub struct NewProperty {
    pub object: Pointer,
    pub name: String,
    pub new_type: NewType,
    pub is_required: bool,
}

pub fn add_property(spec: &mut Document, new: &NewProperty) -> Edited<Pointer> {
    let name = accept!(checked_name(&new.name));
    let object = accept!(keywords_at(spec, &new.object));
    accept!(list_at(object, REQUIRED));
    let properties = object.get(PROPERTIES).and_then(Value::as_object);
    if properties.is_some_and(|properties| properties.contains_key(name)) {
        return Ok(Err(Refusal::PropertyExists(name.to_owned())));
    }
    let at = new.object.child(PROPERTIES).child(name);
    spec.set(&at, new.new_type.schema())?;
    if new.is_required {
        accept!(set_required(spec, &at, true)?);
    }
    Ok(Ok(at))
}

pub fn set_required(spec: &mut Document, property: &Pointer, on: bool) -> Edited<()> {
    let (object, name) = accept!(place_of(spec, property));
    let names = accept!(keywords_at(spec, &object).and_then(|schema| list_at(schema, REQUIRED)));
    let found: Vec<usize> = positions(names, |known| *known == name.as_str()).collect();
    let list = object.child(REQUIRED);
    let count = names.len();
    match (on, found.is_empty()) {
        (true, true) => spec.set(&list.child("-"), json!(name))?,
        (false, false) => remove_from_list(spec, &list, count, found.into_iter())?,
        _ => {}
    }
    Ok(Ok(()))
}

pub fn remove_property(spec: &mut Document, property: &Pointer) -> Edited<()> {
    let (object, _) = accept!(place_of(spec, property));
    let schema = accept!(keywords_at(spec, &object));
    let count = schema
        .get(PROPERTIES)
        .and_then(Value::as_object)
        .map_or(0, |properties| properties.len());
    if list_at(schema, REQUIRED).is_ok() {
        accept!(set_required(spec, property, false)?);
    }
    if count == 1 {
        spec.remove(&object.child(PROPERTIES))?;
    } else {
        spec.remove(property)?;
    }
    Ok(Ok(()))
}

pub fn rename_property(spec: &mut Document, property: &Pointer, new_name: &str) -> Edited<Pointer> {
    let new_name = accept!(checked_name(new_name));
    let (object, old_name) = accept!(place_of(spec, property));
    let renamed = object.child(PROPERTIES).child(new_name);
    if new_name == old_name {
        return Ok(Ok(renamed));
    }
    if spec.get(&renamed).is_some() {
        return Ok(Err(Refusal::PropertyExists(new_name.to_owned())));
    }
    redirect_links(spec, property, &renamed)?;
    rename_in_required(spec, &object, &old_name, new_name)?;
    let discriminator = object.child("discriminator").child("propertyName");
    if spec.get(&discriminator).and_then(Value::as_str) == Some(&old_name) {
        spec.set(&discriminator, json!(new_name))?;
    }
    spec.rename(property, new_name)?;
    Ok(Ok(renamed))
}

fn checked_name(name: &str) -> Result<&str, Refusal> {
    let name = name.trim();
    if name.is_empty() {
        Err(Refusal::NoName)
    } else {
        Ok(name)
    }
}

fn place_of(spec: &Document, property: &Pointer) -> Result<(Pointer, String), Refusal> {
    let object = property.parent().and_then(|list| list.parent()).ok_or(Refusal::Gone)?;
    let name = property.last().ok_or(Refusal::Gone)?;
    if spec.get(property).is_none() {
        return Err(Refusal::Gone);
    }
    Ok((object, name.to_owned()))
}

fn rename_in_required(spec: &mut Document, object: &Pointer, old_name: &str, new_name: &str) -> Result<(), SpecError> {
    let list = object.child(REQUIRED);
    let Some(Value::Array(names)) = spec.get(&list) else {
        return Ok(());
    };
    let count = names.len();
    let is_listed = names.iter().any(|name| name == new_name);
    let found: Vec<usize> = positions(names, |name| name == old_name).collect();
    if is_listed {
        return remove_from_list(spec, &list, count, found.into_iter());
    }
    found
        .into_iter()
        .try_for_each(|index| spec.set(&list.child(index), json!(new_name)))
}

fn redirect_links(spec: &mut Document, from: &Pointer, to: &Pointer) -> Result<(), SpecError> {
    let (old, new) = (encode(from.segments()), encode(to.segments()));
    for holder in spec.usages_of(from) {
        let at = holder.child("$ref");
        let written = spec.get(&at).and_then(Value::as_str).unwrap_or_default();
        let inside = written
            .strip_prefix(&old)
            .filter(|rest| rest.is_empty() || rest.starts_with('/'));
        if let Some(inside) = inside {
            let redirected = format!("{new}{inside}");
            spec.set(&at, json!(redirected))?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/edit/properties.rs"]
mod tests;
