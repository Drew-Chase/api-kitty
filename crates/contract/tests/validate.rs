use serde_json::json;

use super::*;

pub(super) fn messages(root: &Value, schema: &Value, instance: &Value) -> Vec<String> {
    validate(root, schema, instance, Dialect::OpenApi3_1)
        .into_iter()
        .map(|violation| format!("{}|{}", violation.instance_path, violation.message))
        .collect()
}

pub(super) fn check(schema: Value, instance: Value) -> Vec<String> {
    messages(&json!({}), &schema, &instance)
}

#[test]
fn reports_readable_paths() {
    let schema = json!({"properties": {"treats": {"items": {"properties": {"name": {"type": "string"}}}}}});
    assert_eq!(
        check(schema, json!({"treats": [{"name": 4}]})),
        ["treats[0].name|should be text, but is a number"]
    );
}

#[test]
fn caps_the_number_of_violations() {
    let found = check(json!({"items": {"type": "string"}}), json!(vec![1; 500]));
    assert_eq!(found.len(), 50);
}

#[test]
fn survives_circular_references() {
    let root = json!({"a": {"$ref": "#/b"}, "b": {"$ref": "#/a"}, "c": {"allOf": [{"$ref": "#/c"}]}});
    assert!(messages(&root, &root["a"], &json!(1)).is_empty());
    assert!(messages(&root, &root["c"], &json!(1)).is_empty());
}

#[test]
fn checks_recursive_structures() {
    let root = json!({"Node": {"type": "object", "properties": {"next": {"$ref": "#/Node"}}}});
    let instance = json!({"next": {"next": {"next": 3}}});
    assert_eq!(
        messages(&root, &root["Node"], &instance),
        ["next.next.next|should be an object, but is a number"]
    );
}

fn nested(levels: usize) -> Value {
    (0..levels).fold(json!({}), |inner, _| json!({"next": inner}))
}

#[test]
fn branching_recursion_stays_fast() {
    let branch = json!({"type": "object", "properties": {"next": {"$ref": "#/Node"}}});
    let root = json!({"Node": {"anyOf": [branch.clone(), branch.clone()]}, "One": {"oneOf": [branch.clone(), branch]}});
    assert!(messages(&root, &root["Node"], &nested(40)).is_empty());
    let mut failing = nested(40);
    *failing.pointer_mut(&"/next".repeat(40)).unwrap() = json!(1);
    assert!(!messages(&root, &root["Node"], &failing).is_empty());
}

#[test]
fn deep_schemas_stop_without_overflowing() {
    let mut schemas = serde_json::Map::new();
    for index in 0..2_000 {
        let next = format!("#/schemas/{}", index + 1);
        schemas.insert(index.to_string(), json!({"allOf": [{"$ref": next}]}));
    }
    let root = json!({ "schemas": schemas });
    let found = messages(&root, &root["schemas"]["0"], &json!(1));
    assert_eq!(found.len(), 1);
    assert!(found[0].contains("not checked completely"));
}

#[test]
fn deeply_nested_values_fit_in_a_small_stack() {
    let worker = std::thread::Builder::new().stack_size(1024 * 1024);
    let handle = worker.spawn(|| {
        let root = json!({"Node": {"properties": {"next": {"oneOf": [{"$ref": "#/Node"}, {"type": "null"}]}}}});
        messages(&root, &root["Node"], &nested(120))
    });
    assert!(handle.unwrap().join().unwrap().is_empty());
}
