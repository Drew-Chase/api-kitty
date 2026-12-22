use kitten_spec::{Document, Pointer};
use serde_json::{Value, json};

use super::{EditResult, Outcome};
use crate::screens::endpoint_editor::place::{Part, Place, endpoint_at, is_3_0};
use crate::state::OperationKey;

const NOT_A_STATUS: &str = "Use a status from 100 to 599, a range such as 4XX, or default.";
const LAST_RESPONSE: &str = "An endpoint needs at least one response. Add another one before removing this.";

pub fn add(spec: &mut Document, key: &OperationKey, status: &str, description: &str) -> EditResult {
    let Some(responses) = responses_at(spec, key) else {
        return Ok(Outcome::Gone);
    };
    if let Some(refusal) = refusal(spec, &responses, status) {
        return Outcome::refused(refusal);
    }
    spec.set(&responses.child(status), json!({ "description": description }))?;
    Ok(Outcome::Done)
}

pub fn remove(spec: &mut Document, key: &OperationKey, status: &str) -> EditResult {
    let place = Place::new(key, Part::Response(status.to_owned()));
    let (Some(at), Some(responses)) = (place.written_at(spec), responses_at(spec, key)) else {
        return Ok(Outcome::Gone);
    };
    let entries = spec.get(&responses).and_then(Value::as_object);
    let has_extensions = entries.is_some_and(|entries| entries.keys().any(|name| name.starts_with("x-")));
    let is_last = entries.is_some_and(|entries| entries.keys().filter(|name| !name.starts_with("x-")).count() == 1);
    match (is_last, is_3_0(spec), has_extensions) {
        (true, true, _) => return Outcome::refused(LAST_RESPONSE),
        (true, false, false) => spec.remove(&responses)?,
        _ => spec.remove(&at)?,
    }
    Ok(Outcome::Done)
}

pub fn set_status(spec: &mut Document, key: &OperationKey, from: &str, to: &str) -> EditResult {
    let place = Place::new(key, Part::Response(from.to_owned()));
    let (Some(at), Some(responses)) = (place.written_at(spec), responses_at(spec, key)) else {
        return Ok(Outcome::Gone);
    };
    if from == to {
        return Ok(Outcome::Done);
    }
    if let Some(refusal) = refusal(spec, &responses, to) {
        return Outcome::refused(refusal);
    }
    spec.rename(&at, to)?;
    Ok(Outcome::Done)
}

fn responses_at(spec: &Document, key: &OperationKey) -> Option<Pointer> {
    Some(endpoint_at(spec, key)?.child("responses"))
}

fn refusal(spec: &Document, responses: &Pointer, status: &str) -> Option<String> {
    if !is_status(status) {
        return Some(NOT_A_STATUS.to_owned());
    }
    let is_taken = spec.get(&responses.child(status)).is_some();
    is_taken.then(|| format!("This endpoint already has a {status} response."))
}

pub fn is_status(status: &str) -> bool {
    let [first, rest @ ..] = status.as_bytes() else {
        return false;
    };
    let is_code = rest.len() == 2 && rest.iter().all(u8::is_ascii_digit);
    status == "default" || ((b'1'..=b'5').contains(first) && (is_code || rest == b"XX"))
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/edits/responses.rs"]
mod tests;
