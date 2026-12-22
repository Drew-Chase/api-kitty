use std::collections::HashSet;

use kitten_spec::Pointer;
use serde_json::Value;

use super::kind::{Kind, Shape, kind_of};

const DEEPEST_ROW: usize = 12;
const DEEPEST_ARRAY: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct PropertyRow {
    pub pointer: Pointer,
    pub name: String,
    pub depth: usize,
    pub is_required: bool,
    pub is_open: Option<bool>,
}

pub fn object_home(at: &Pointer, schema: &Value) -> Option<Pointer> {
    find_object(at, schema, DEEPEST_ARRAY).map(|(at, _)| at)
}

fn find_object<'a>(at: &Pointer, schema: &'a Value, depth: usize) -> Option<(Pointer, &'a Value)> {
    let Shape::Described(keywords) = Shape::of(schema) else {
        return None;
    };
    match kind_of(keywords)? {
        Kind::Object => Some((at.clone(), schema)),
        Kind::Array => find_object(&at.child("items"), keywords.get("items")?, depth.checked_sub(1)?),
        _ => None,
    }
}

pub fn property_rows(at: &Pointer, schema: &Value, open: &HashSet<Pointer>) -> Vec<PropertyRow> {
    let mut rows = Vec::new();
    add_rows(at, schema, open, 0, &mut rows);
    rows
}

fn add_rows(at: &Pointer, schema: &Value, open: &HashSet<Pointer>, depth: usize, rows: &mut Vec<PropertyRow>) {
    let Some((home, object)) = find_object(at, schema, DEEPEST_ARRAY) else {
        return;
    };
    let Some(Value::Object(properties)) = object.get("properties") else {
        return;
    };
    let required = object.get("required").and_then(Value::as_array);
    let required: HashSet<&str> = required.into_iter().flatten().filter_map(Value::as_str).collect();
    let list = home.child("properties");
    for (name, property) in properties {
        let pointer = list.child(name);
        let can_open = depth < DEEPEST_ROW && has_properties(&pointer, property);
        let is_open = can_open.then(|| open.contains(&pointer));
        rows.push(PropertyRow {
            pointer: pointer.clone(),
            name: name.clone(),
            depth,
            is_required: required.contains(name.as_str()),
            is_open,
        });
        if is_open == Some(true) {
            add_rows(&pointer, property, open, depth + 1, rows);
        }
    }
}

fn has_properties(at: &Pointer, schema: &Value) -> bool {
    let object = find_object(at, schema, DEEPEST_ARRAY);
    let properties = object.and_then(|(_, object)| object.get("properties")?.as_object());
    properties.is_some_and(|properties| !properties.is_empty())
}

pub fn property_name(at: &Pointer) -> Option<&str> {
    let [.., list, name] = at.segments() else { return None };
    (list == "properties").then_some(name)
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/tree.rs"]
mod tests;
