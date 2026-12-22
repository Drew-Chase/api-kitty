use std::collections::HashMap;

use serde_json::Value;

use super::OpenDocument;
use crate::state::{OperationKey, Snapshot};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ChangedPlace {
    Operation(OperationKey),
    Schema(String),
    Elsewhere,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnsavedChange {
    pub place: ChangedPlace,
    pub kind: ChangeKind,
}

type Entries<'a> = Vec<(ChangedPlace, Option<&'a Value>)>;

impl OpenDocument {
    pub fn unsaved_changes(&self) -> Vec<UnsavedChange> {
        if !self.is_dirty() {
            return Vec::new();
        }
        let mut changes = compare(&places(&self.saved), &places(&self.snapshot));
        if changes.is_empty() || differs_elsewhere(&self.saved, &self.snapshot) {
            changes.push(UnsavedChange {
                place: ChangedPlace::Elsewhere,
                kind: ChangeKind::Changed,
            });
        }
        changes
    }

    pub fn is_operation_changed(&self, key: &OperationKey) -> bool {
        self.is_dirty() && operation_value(&self.saved, key) != operation_value(&self.snapshot, key)
    }
}

fn operation_value<'a>(snapshot: &'a Snapshot, key: &OperationKey) -> Option<&'a Value> {
    snapshot.document.get(&snapshot.outline.operation(key)?.pointer)
}

fn places(snapshot: &Snapshot) -> Entries<'_> {
    let operations = snapshot.outline.operations.iter().map(|operation| {
        let place = ChangedPlace::Operation(OperationKey::of(operation));
        (place, snapshot.document.get(&operation.pointer))
    });
    let schemas = snapshot.outline.schemas.iter().map(|schema| {
        let place = ChangedPlace::Schema(schema.name.clone());
        (place, Some(&schema.schema))
    });
    operations.chain(schemas).collect()
}

fn compare(before: &Entries<'_>, after: &Entries<'_>) -> Vec<UnsavedChange> {
    let known_before: HashMap<_, _> = before.iter().map(|(place, value)| (place, value)).collect();
    let known_after: HashMap<_, _> = after.iter().map(|(place, value)| (place, value)).collect();
    let present = after.iter().filter_map(|(place, value)| {
        let kind = match known_before.get(place) {
            None => ChangeKind::Added,
            Some(old) if *old != value => ChangeKind::Changed,
            Some(_) => return None,
        };
        Some((place, kind))
    });
    let removed = before.iter().filter(|(place, _)| !known_after.contains_key(place));
    present
        .chain(removed.map(|(place, _)| (place, ChangeKind::Removed)))
        .map(|(place, kind)| UnsavedChange {
            place: place.clone(),
            kind,
        })
        .collect()
}

fn differs_elsewhere(before: &Snapshot, after: &Snapshot) -> bool {
    other_sections(before.document.value()) != other_sections(after.document.value())
}

fn other_sections(root: &Value) -> Vec<(&String, &Value)> {
    let sections = root.as_object().into_iter().flatten();
    let components = root.get("components").and_then(Value::as_object).into_iter().flatten();
    let sections = sections.filter(|(name, _)| !matches!(name.as_str(), "paths" | "components"));
    let components = components.filter(|(name, _)| name.as_str() != "schemas");
    sections.chain(components).collect()
}

#[cfg(test)]
#[path = "../../../tests/state/document/changes.rs"]
mod tests;
