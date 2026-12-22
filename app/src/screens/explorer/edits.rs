use kitten_spec::{Document, Method, Operation, Pointer, SpecError};
use serde_json::{Map, Value};

use crate::state::OperationKey;

pub fn delete(spec: &mut Document, key: &OperationKey) -> Result<(), SpecError> {
    let Some(operation) = find(spec, key) else {
        return Ok(());
    };
    match operation.pointer.parent() {
        Some(path_item) if is_only_operation(spec, &path_item) => spec.remove(&path_item),
        _ => spec.remove(&operation.pointer),
    }
}

pub fn duplicate(spec: &mut Document, key: &OperationKey) -> Result<Option<OperationKey>, SpecError> {
    let Some(operation) = find(spec, key) else {
        return Ok(None);
    };
    let Some(mut copy) = spec.get(&operation.pointer).cloned() else {
        return Ok(None);
    };
    name_copy(spec, &operation, &mut copy);
    let mut path_item = Map::new();
    let shared = operation.pointer.parent().map(|parent| parent.child("parameters"));
    if let Some(parameters) = shared.and_then(|at| spec.get(&at)) {
        path_item.insert("parameters".to_owned(), parameters.clone());
    }
    path_item.insert(operation.method.key().to_owned(), copy);
    let path = free_path(spec, &operation.path);
    let at = Pointer::root().child("paths").child(&path);
    spec.set(&at, Value::Object(path_item))?;
    Ok(Some(OperationKey::new(operation.method, path)))
}

fn find(spec: &Document, key: &OperationKey) -> Option<Operation> {
    let mut operations = spec.operations().into_iter();
    operations.find(|operation| OperationKey::of(operation) == *key)
}

fn is_only_operation(spec: &Document, path_item: &Pointer) -> bool {
    let is_under_paths = path_item.segments().first().is_some_and(|segment| segment == "paths");
    let keys = spec.get(path_item).and_then(Value::as_object);
    let operations = keys.map(|item| item.keys().filter(|key| Method::from_key(key).is_some()).count());
    is_under_paths && operations == Some(1)
}

fn name_copy(spec: &Document, operation: &Operation, copy: &mut Value) {
    let Some(fields) = copy.as_object_mut() else { return };
    if let Some(id) = &operation.operation_id {
        let operations = spec.operations();
        let is_taken = |candidate: &str| {
            let mut ids = operations.iter().filter_map(|other| other.operation_id.as_deref());
            ids.any(|other| other == candidate)
        };
        let id = first_free(&format!("{id}Copy"), "", is_taken);
        fields.insert("operationId".to_owned(), Value::String(id));
    }
    if let Some(summary) = &operation.summary {
        fields.insert("summary".to_owned(), Value::String(format!("{summary} (copy)")));
    }
}

fn free_path(spec: &Document, path: &str) -> String {
    let base = format!("{}/copy", path.trim_end_matches('/'));
    let paths = spec.value().get("paths").and_then(Value::as_object);
    first_free(&base, "-", |candidate| {
        paths.is_some_and(|paths| paths.contains_key(candidate))
    })
}

fn first_free(base: &str, separator: &str, is_taken: impl Fn(&str) -> bool) -> String {
    let numbered = (2..).map(|number| format!("{base}{separator}{number}"));
    let mut candidates = std::iter::once(base.to_owned()).chain(numbered);
    candidates
        .find(|candidate| !is_taken(candidate))
        .unwrap_or_else(|| base.to_owned())
}

#[cfg(test)]
#[path = "../../../tests/screens/explorer/edits.rs"]
mod tests;
