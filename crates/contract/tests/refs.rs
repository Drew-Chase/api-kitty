use serde_json::json;

use super::*;

#[test]
fn looks_up_escaped_pointers() {
    let root = json!({"a/b": {"c d": 1}});
    assert_eq!(lookup(&root, "#/a~1b/c%20d"), Some(&json!(1)));
    assert_eq!(lookup(&root, "#"), Some(&root));
}

#[test]
fn ignores_external_references() {
    let root = json!({});
    assert_eq!(lookup(&root, "other.yaml#/a"), None);
}

#[test]
fn follows_chains_and_stops_at_cycles() {
    let root = json!({"a": {"$ref": "#/b"}, "b": 2, "c": {"$ref": "#/c"}});
    assert_eq!(follow(&root, &root["a"]), Some(&json!(2)));
    assert_eq!(follow(&root, &root["c"]), None);
}

#[test]
fn names_a_reference_after_its_last_segment() {
    assert_eq!(name_of("#/components/schemas/Cat~1Dog"), "Cat/Dog");
}
