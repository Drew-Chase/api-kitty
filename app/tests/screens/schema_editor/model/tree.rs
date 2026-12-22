use std::collections::HashSet;

use serde_json::{Value, json};

use super::{object_home, property_name, property_rows};
use crate::support::at;

fn visit() -> Value {
    json!({
        "type": "object",
        "required": ["cat"],
        "properties": {
            "cat": { "$ref": "#/components/schemas/Visit" },
            "guests": { "type": "array", "items": {
                "type": "object",
                "required": ["name"],
                "properties": { "name": { "type": "string" }, "broken": 4 }
            } },
            "note": true
        }
    })
}

#[test]
fn closed_rows_show_only_the_first_level() {
    let rows = property_rows(&at("/s"), &visit(), &HashSet::new());
    let shown: Vec<_> = rows
        .iter()
        .map(|row| (row.name.as_str(), row.is_required, row.is_open))
        .collect();
    let expected = [
        ("cat", true, None),
        ("guests", false, Some(false)),
        ("note", false, None),
    ];
    assert_eq!(shown, expected);
}

#[test]
fn an_open_array_shows_what_its_items_hold() {
    let open = HashSet::from([at("/s/properties/guests"), at("/s/properties/cat")]);
    let rows = property_rows(&at("/s"), &visit(), &open);
    let inner: Vec<_> = rows.iter().filter(|row| row.depth == 1).collect();
    assert_eq!(rows.len(), 5);
    assert_eq!(inner[0].pointer, at("/s/properties/guests/items/properties/name"));
    assert!(inner[0].is_required && !inner[1].is_required);
}

#[test]
fn nesting_stops_at_a_limit() {
    let mut schema = json!({ "type": "string" });
    let mut open = HashSet::new();
    let mut pointer = at("/s");
    for _ in 0..60 {
        schema = json!({ "properties": { "a": schema } });
        pointer = pointer.child("properties").child("a");
        open.insert(pointer.clone());
    }
    assert_eq!(property_rows(&at("/s"), &schema, &open).len(), 13);
}

#[test]
fn properties_go_into_the_object_or_the_items() {
    let list = json!({ "type": "array", "items": { "type": "object" } });
    assert_eq!(object_home(&at("/s"), &list), Some(at("/s/items")));
    for other in [
        json!({ "type": "string" }),
        json!({ "$ref": "#/x" }),
        json!(true),
        json!({ "oneOf": [] }),
    ] {
        assert_eq!(object_home(&at("/s"), &other), None);
    }
}

#[test]
fn only_properties_have_a_name() {
    assert_eq!(property_name(&at("/s/properties/items")), Some("items"));
    assert_eq!(property_name(&at("/s/properties/guests/items")), None);
}
