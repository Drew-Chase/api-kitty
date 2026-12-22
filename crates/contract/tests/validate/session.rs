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
