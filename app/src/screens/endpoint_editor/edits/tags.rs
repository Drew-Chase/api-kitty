use kitten_spec::Document;
use serde_json::Value;

use super::{EditResult, Outcome, remove_entry};
use crate::screens::endpoint_editor::place::endpoint_at;
use crate::state::OperationKey;

pub fn add(spec: &mut Document, key: &OperationKey, tag: &str) -> EditResult {
    let Some(endpoint) = endpoint_at(spec, key) else {
        return Ok(Outcome::Gone);
    };
    let list = endpoint.child("tags");
    if position(spec.get(&list), tag).is_some() {
        return Outcome::refused(format!("This endpoint already has the tag {tag}."));
    }
    spec.set(&list.child("-"), tag.into())?;
    Ok(Outcome::Done)
}

pub fn remove(spec: &mut Document, key: &OperationKey, tag: &str) -> EditResult {
    let list = endpoint_at(spec, key).map(|endpoint| endpoint.child("tags"));
    let found = list.and_then(|list| Some(list.child(position(spec.get(&list), tag)?)));
    match found {
        Some(at) => remove_entry(spec, &at),
        None => Ok(Outcome::Gone),
    }
}

fn position(tags: Option<&Value>, tag: &str) -> Option<usize> {
    tags?.as_array()?.iter().position(|written| written == tag)
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/edits/tags.rs"]
mod tests;
