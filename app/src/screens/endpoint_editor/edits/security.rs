use kitten_spec::Document;
use serde_json::{Map, Value, json};

use super::{EditResult, Outcome, replace};
use crate::screens::endpoint_editor::place::endpoint_at;
use crate::state::OperationKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SecurityMode {
    Inherited,
    Open,
    Own,
}

impl SecurityMode {
    pub const ALL: [Self; 3] = [Self::Inherited, Self::Open, Self::Own];

    pub fn of(written: Option<&Value>) -> Self {
        match written {
            None => Self::Inherited,
            Some(Value::Array(choices)) if choices.is_empty() => Self::Open,
            Some(_) => Self::Own,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Inherited => "Same as the whole spec",
            Self::Open => "No credentials",
            Self::Own => "Its own",
        }
    }
}

pub fn own_security(inherited: Option<&Value>, first_scheme: Option<&str>) -> Option<Value> {
    let copied = inherited.filter(|inherited| SecurityMode::of(Some(inherited)) == SecurityMode::Own);
    let fresh = first_scheme.map(|scheme| json!([{ scheme: [] }]));
    copied.cloned().or(fresh)
}

pub fn write(spec: &mut Document, key: &OperationKey, before: Option<&Value>, after: Option<Value>) -> EditResult {
    match endpoint_at(spec, key) {
        Some(endpoint) => replace(spec, &endpoint.child("security"), before, after),
        None => Ok(Outcome::Gone),
    }
}

pub fn with_choice(written: &Value, scheme: &str) -> Value {
    let mut choices = written.as_array().cloned().unwrap_or_default();
    choices.push(json!({ scheme: [] }));
    Value::Array(choices)
}

pub fn without_choice(written: &Value, index: usize) -> Value {
    let mut choices = written.as_array().cloned().unwrap_or_default();
    if index < choices.len() {
        choices.remove(index);
    }
    Value::Array(choices)
}

pub fn with_scheme(written: &Value, index: usize, scheme: &str) -> Value {
    change_choice(written, index, |choice| {
        choice.entry(scheme).or_insert_with(|| json!([]));
    })
}

pub fn without_scheme(written: &Value, index: usize, scheme: &str) -> Value {
    change_choice(written, index, |choice| {
        choice.shift_remove(scheme);
    })
}

pub fn toggle_scope(written: &Value, index: usize, scheme: &str, scope: &str) -> Value {
    change_choice(written, index, |choice| {
        let Some(Value::Array(scopes)) = choice.get_mut(scheme) else {
            return;
        };
        match scopes.iter().position(|written| written == scope) {
            Some(position) => _ = scopes.remove(position),
            None => scopes.push(scope.into()),
        }
    })
}

fn change_choice(written: &Value, index: usize, change: impl FnOnce(&mut Map<String, Value>)) -> Value {
    let mut written = written.clone();
    if let Some(Value::Object(choice)) = written.get_mut(index) {
        change(choice);
    }
    written
}

pub fn scopes_of(spec: &Document, scheme: &str) -> Vec<String> {
    let at = kitten_spec::Pointer::root()
        .child("components")
        .child("securitySchemes")
        .child(scheme);
    let flows = spec
        .resolve(&at)
        .and_then(|(_, scheme)| scheme.get("flows")?.as_object());
    let mut scopes = Vec::new();
    for flow in flows.into_iter().flat_map(Map::values) {
        let declared = flow.get("scopes").and_then(Value::as_object);
        for scope in declared.into_iter().flat_map(Map::keys) {
            if !scopes.contains(scope) {
                scopes.push(scope.clone());
            }
        }
    }
    scopes
}

#[cfg(test)]
#[path = "../../../../tests/screens/endpoint_editor/edits/security.rs"]
mod tests;
