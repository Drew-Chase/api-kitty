pub mod content;
pub mod parameters;
pub mod responses;
pub mod security;
pub mod tags;
pub mod text;

use kitten_spec::{Document, Pointer, SpecError};
use serde_json::Value;

use crate::state::EditError;

pub const CHANGED_ELSEWHERE: &str = "This was changed somewhere else in the meantime, so nothing was written.";
const GONE: &str = "This is no longer in the spec, so nothing was written.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    ChangedElsewhere,
    Gone,
    Refused(String),
}

pub type EditResult = Result<Outcome, SpecError>;

impl Outcome {
    pub fn refused(reason: impl Into<String>) -> EditResult {
        Ok(Self::Refused(reason.into()))
    }

    pub fn message(self) -> Option<String> {
        match self {
            Self::Done => None,
            Self::ChangedElsewhere => Some(CHANGED_ELSEWHERE.to_owned()),
            Self::Gone => Some(GONE.to_owned()),
            Self::Refused(reason) => Some(reason),
        }
    }
}

pub fn failure_of(result: Result<Outcome, EditError>) -> Option<String> {
    match result {
        Ok(outcome) => outcome.message(),
        Err(error) => Some(error.to_string()),
    }
}

pub fn replace(spec: &mut Document, at: &Pointer, before: Option<&Value>, after: Option<Value>) -> EditResult {
    if spec.get(at) != before {
        return Ok(Outcome::ChangedElsewhere);
    }
    match after {
        after if after.as_ref() == before => {}
        Some(after) => spec.set(at, after)?,
        None => spec.remove(at)?,
    }
    Ok(Outcome::Done)
}

pub fn remove_entry(spec: &mut Document, at: &Pointer) -> EditResult {
    let holder = at.parent().filter(|holder| entry_count(spec, holder) == 1);
    spec.remove(&holder.unwrap_or_else(|| at.clone()))?;
    Ok(Outcome::Done)
}

pub fn entry_count(spec: &Document, at: &Pointer) -> usize {
    match spec.get(at) {
        Some(Value::Array(items)) => items.len(),
        Some(Value::Object(entries)) => entries.len(),
        _ => 0,
    }
}
