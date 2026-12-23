use std::time::{Duration, Instant};

use serde_json::json;

use super::*;

#[test]
fn reports_nothing_after_the_budget_runs_out() {
    let root = json!({});
    let schema = json!({"not": {"type": "string"}});
    let instance = json!("text");
    let mut session = Session::new(&root, Dialect::OpenApi3_1, Direction::Either, &instance);
    session.budget = 1;
    session.evaluate(&schema, &instance);
    let outcome = session.finish();
    assert!(!outcome.complete);
    assert!(outcome.violations.is_empty());
}

#[test]
fn remembers_missing_references() {
    let root = json!({});
    let schema = json!({"$ref": "#/components/schemas/Problm"});
    let instance = json!(1);
    let mut session = Session::new(&root, Dialect::OpenApi3_0, Direction::Either, &instance);
    session.evaluate(&schema, &instance);
    assert_eq!(session.finish().missing_references, ["#/components/schemas/Problm"]);
}

#[test]
fn siblings_of_a_reference_depend_on_the_dialect() {
    let root = json!({"Name": {"type": "string"}});
    let schema = json!({"$ref": "#/Name", "maxLength": 1});
    let instance = json!("long");
    let older = crate::validate::validate(&root, &schema, &instance, Dialect::OpenApi3_0);
    let newer = crate::validate::validate(&root, &schema, &instance, Dialect::OpenApi3_1);
    assert!(older.is_empty());
    assert_eq!(newer.len(), 1);
}

#[test]
fn nullable_only_applies_to_the_older_dialect() {
    let root = json!({});
    let schema = json!({"type": "string", "nullable": true, "enum": ["a"]});
    let older = crate::validate::validate(&root, &schema, &json!(null), Dialect::OpenApi3_0);
    let newer = crate::validate::validate(&root, &schema, &json!(null), Dialect::OpenApi3_1);
    assert!(older.is_empty());
    assert!(!newer.is_empty());
}

#[test]
fn a_pattern_for_property_names_is_compiled_once() {
    let root = json!({});
    let keys = (0..10_000).map(|index| (format!("key_{index}"), json!(index)));
    let instance: Value = keys.collect::<serde_json::Map<_, _>>().into();
    let started = Instant::now();
    for pattern in ["^[\\p{L}\\p{N}_-]{1,64}$", "^[a-z0-9]([-a-z0-9_]{0,61}[a-z0-9])?$"] {
        let schema = json!({"propertyNames": {"pattern": pattern}});
        assert!(crate::validate::validate(&root, &schema, &instance, Dialect::OpenApi3_1).is_empty());
    }
    assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
}

#[test]
fn names_and_values_can_share_a_pattern() {
    let root = json!({});
    let text = json!({"pattern": "^[a-z]+$"});
    let schema = json!({"propertyNames": text, "additionalProperties": text});
    let instance = json!({"good": "good", "Bad": "good", "fine": "Bad"});
    let violations = crate::validate::validate(&root, &schema, &instance, Dialect::OpenApi3_1);
    assert_eq!(violations.len(), 2);
}
