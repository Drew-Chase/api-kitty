use kitten_spec::{Method, Pointer};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Info,
    Server,
    Tag,
    PathItem,
    Operation,
    Parameter,
    RequestBody,
    Response,
    Schema,
    SecurityScheme,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    pub kind: Kind,
    pub pointer: Pointer,
}

pub fn subject_of(root: &Value, cursor: &Pointer) -> Subject {
    let segments: Vec<&str> = cursor.segments().iter().map(String::as_str).collect();
    let found = (1..=segments.len()).rev().find_map(|length| {
        let prefix = &segments[..length];
        let kind = kind_of(prefix)?;
        let pointer = pointer_to(prefix);
        let is_only_a_link = kind == Kind::Schema && reference_at(root, &pointer).is_some();
        (!is_only_a_link || prefix.starts_with(&["components"])).then_some(Subject { kind, pointer })
    });
    found.unwrap_or_else(|| Subject {
        kind: Kind::Info,
        pointer: Pointer::root().child("info"),
    })
}

pub fn pointer_to(segments: &[&str]) -> Pointer {
    segments
        .iter()
        .fold(Pointer::root(), |pointer, segment| pointer.child(segment))
}

pub fn reference_at<'a>(root: &'a Value, pointer: &Pointer) -> Option<&'a str> {
    let node = pointer.segments().iter().try_fold(root, |node, segment| match node {
        Value::Array(items) => items.get(segment.parse::<usize>().ok()?),
        other => other.get(segment),
    })?;
    node.get("$ref")?.as_str()
}

fn kind_of(segments: &[&str]) -> Option<Kind> {
    match segments {
        ["info"] => Some(Kind::Info),
        ["servers", _] => Some(Kind::Server),
        ["tags", _] => Some(Kind::Tag),
        ["components", section, _] => component_kind(section),
        ["paths", _] => Some(Kind::PathItem),
        ["paths", _, method] if Method::from_key(method).is_some() => Some(Kind::Operation),
        ["paths", .., "parameters", _] => Some(Kind::Parameter),
        ["paths", _, _, "responses", _] => Some(Kind::Response),
        ["paths", _, _, "requestBody"] => Some(Kind::RequestBody),
        [first, .., "schema" | "items"] if matches!(*first, "paths" | "components") => Some(Kind::Schema),
        [first, .., "properties", _] if matches!(*first, "paths" | "components") => Some(Kind::Schema),
        _ => None,
    }
}

fn component_kind(section: &str) -> Option<Kind> {
    match section {
        "schemas" => Some(Kind::Schema),
        "parameters" => Some(Kind::Parameter),
        "responses" => Some(Kind::Response),
        "requestBodies" => Some(Kind::RequestBody),
        "securitySchemes" => Some(Kind::SecurityScheme),
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/source_view/subject.rs"]
mod tests;
