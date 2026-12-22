use kitten_spec::{Document, Pointer};
use serde_json::{Value, json};

use super::{EditResult, Outcome, remove_entry};
use crate::screens::endpoint_editor::place::{Level, ParameterId, Part, Place, parameters_at, parameters_in};
use crate::state::OperationKey;

const PATH: &str = "path";

#[derive(Clone, Debug, PartialEq)]
pub struct NewParameter {
    pub level: Level,
    pub name: String,
    pub location: String,
    pub schema: Value,
}

pub fn add(spec: &mut Document, key: &OperationKey, new: NewParameter) -> EditResult {
    let Some(list) = parameters_at(spec, key, new.level) else {
        return Ok(Outcome::Gone);
    };
    if is_taken(spec, &list, new.level, &new.name, &new.location, None) {
        return already_there(&new.name, &new.location);
    }
    let mut parameter = json!({ "name": new.name, "in": new.location });
    if new.location == PATH {
        parameter["required"] = Value::Bool(true);
    }
    parameter["schema"] = new.schema;
    spec.set(&list.child("-"), parameter)?;
    Ok(Outcome::Done)
}

pub fn remove(spec: &mut Document, key: &OperationKey, id: &ParameterId) -> EditResult {
    match place_of(key, id).written_at(spec) {
        Some(at) => remove_entry(spec, &at),
        None => Ok(Outcome::Gone),
    }
}

pub fn rename(spec: &mut Document, key: &OperationKey, id: &ParameterId, name: &str) -> EditResult {
    change_identity(spec, key, id, name, &id.location)
}

pub fn set_location(spec: &mut Document, key: &OperationKey, id: &ParameterId, location: &str) -> EditResult {
    change_identity(spec, key, id, &id.name, location)
}

fn change_identity(
    spec: &mut Document,
    key: &OperationKey,
    id: &ParameterId,
    name: &str,
    location: &str,
) -> EditResult {
    let place = place_of(key, id);
    let (Some(written), Some(at)) = (place.written_at(spec), place.resolved_at(spec)) else {
        return Ok(Outcome::Gone);
    };
    let list = written.parent().unwrap_or_default();
    if is_taken(spec, &list, id.level, name, location, Some(&written)) {
        return already_there(name, location);
    }
    if name != id.name {
        spec.set(&at.child("name"), name.into())?;
    }
    if location != id.location {
        spec.set(&at.child("in"), location.into())?;
        if location == PATH && spec.get(&at.child("required")) != Some(&Value::Bool(true)) {
            spec.set(&at.child("required"), Value::Bool(true))?;
        }
    }
    Ok(Outcome::Done)
}

fn place_of(key: &OperationKey, id: &ParameterId) -> Place {
    Place::new(key, Part::Parameter(id.clone()))
}

fn is_taken(
    spec: &Document,
    list: &Pointer,
    level: Level,
    name: &str,
    location: &str,
    except: Option<&Pointer>,
) -> bool {
    let parameters = parameters_in(spec, list, level);
    parameters.iter().any(|other| {
        let is_itself = except == Some(&list.child(other.index));
        !is_itself && other.name == name && other.location == location
    })
}

fn already_there(name: &str, location: &str) -> EditResult {
    Outcome::refused(format!(
        "There is already a {location} parameter called {name}. Choose another name."
    ))
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/edits/parameters.rs"]
mod tests;
