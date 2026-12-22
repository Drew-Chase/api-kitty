use kitten_spec::{Method, Pointer};

use crate::state::OperationKey;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Operation(OperationKey),
    Schema(String),
    Elsewhere(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usage {
    pub pointer: Pointer,
    pub place: Place,
    pub detail: String,
}

impl Usage {
    pub fn at(pointer: Pointer) -> Self {
        let (place, detail) = describe(pointer.segments());
        Self { pointer, place, detail }
    }
}

fn describe(segments: &[String]) -> (Place, String) {
    let segments: Vec<&str> = segments.iter().map(String::as_str).collect();
    match segments.as_slice() {
        ["paths", path, method, inside @ ..] => match Method::from_key(method) {
            Some(method) => {
                let key = OperationKey::new(method, *path);
                (Place::Operation(key), operation_part(inside))
            }
            None => (Place::Elsewhere((*path).to_owned()), "every method".to_owned()),
        },
        ["components", "schemas", name, inside @ ..] => (Place::Schema((*name).to_owned()), schema_part(inside)),
        ["components", group, name, ..] => (Place::Elsewhere((*name).to_owned()), shared_part(group).to_owned()),
        ["webhooks", name, ..] => (Place::Elsewhere((*name).to_owned()), "webhook".to_owned()),
        _ => (Place::Elsewhere("The spec".to_owned()), String::new()),
    }
}

fn operation_part(inside: &[&str]) -> String {
    match inside {
        ["responses", status, "headers", name, ..] => format!("{status} response, {name} header"),
        ["responses", status, ..] => format!("{status} response"),
        ["requestBody", ..] => "request body".to_owned(),
        ["parameters", ..] => "parameter".to_owned(),
        ["callbacks", name, ..] => format!("{name} callback"),
        _ => String::new(),
    }
}

fn schema_part(inside: &[&str]) -> String {
    let mut names = Vec::new();
    let mut rest = inside;
    while let [keyword, after @ ..] = rest {
        rest = after;
        if let ("properties", [name, after @ ..]) = (*keyword, after) {
            names.push(*name);
            rest = after;
        }
    }
    if names.is_empty() {
        "schema".to_owned()
    } else {
        format!("{} property", names.join("."))
    }
}

fn shared_part(group: &str) -> &'static str {
    match group {
        "responses" => "shared response",
        "parameters" => "shared parameter",
        "requestBodies" => "shared request body",
        "headers" => "shared header",
        "callbacks" => "shared callback",
        "pathItems" => "shared path",
        _ => "shared component",
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/usage.rs"]
mod tests;
