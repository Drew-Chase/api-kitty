use kitten_spec::Document;
use serde_json::Value;

use super::{EditResult, Outcome, replace};
use crate::screens::endpoint_editor::place::Place;

pub fn write_text(
    spec: &mut Document,
    place: &Place,
    field: &str,
    before: Option<&Value>,
    after: Option<String>,
) -> EditResult {
    match place.field_at(spec, field) {
        Some(at) => replace(spec, &at, before, after.map(Value::String)),
        None => Ok(Outcome::Gone),
    }
}

pub fn write_flag(spec: &mut Document, place: &Place, field: &str, on: bool) -> EditResult {
    let Some(at) = place.field_at(spec, field) else {
        return Ok(Outcome::Gone);
    };
    let is_on = spec.get(&at) == Some(&Value::Bool(true));
    if on && !is_on {
        spec.set(&at, Value::Bool(true))?;
    } else if !on && is_on {
        spec.remove(&at)?;
    }
    Ok(Outcome::Done)
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/edits/text.rs"]
mod tests;
