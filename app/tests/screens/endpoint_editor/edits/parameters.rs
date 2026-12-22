use kitten_spec::{Document, Method};
use serde_json::json;

use super::{NewParameter, add, remove, rename, set_location};
use crate::screens::endpoint_editor::edits::Outcome;
use crate::screens::endpoint_editor::place::{Level, ParameterId};
use crate::state::OperationKey;
use crate::support::{at, spec};

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats/{catId}:
    parameters:
      - $ref: '#/components/parameters/CatId'   # shared
    get:
      parameters:
        # How many
        - name: limit
          in: query
          x-note: keep
          schema: { type: integer }
      responses: { '200': { description: OK } }
components:
  parameters:
    CatId: { name: catId, in: path, required: true, schema: { type: string } }
";

fn key() -> OperationKey {
    OperationKey::new(Method::Get, "/cats/{catId}")
}

fn id(level: Level, name: &str, location: &str) -> ParameterId {
    ParameterId {
        level,
        index: 0,
        name: name.into(),
        location: location.into(),
    }
}

fn new(level: Level, name: &str, location: &str) -> NewParameter {
    NewParameter {
        level,
        name: name.into(),
        location: location.into(),
        schema: json!({ "type": "string" }),
    }
}

fn limit() -> ParameterId {
    id(Level::Endpoint, "limit", "query")
}

#[test]
fn a_new_parameter_leaves_the_others_alone() {
    let mut spec = spec(SPEC);
    assert_eq!(
        add(&mut spec, &key(), new(Level::Endpoint, "page", "query")).unwrap(),
        Outcome::Done
    );
    let added = spec.get(&at("/paths/~1cats~1{catId}/get/parameters/1"));
    assert_eq!(
        added,
        Some(&json!({ "name": "page", "in": "query", "schema": { "type": "string" } }))
    );
    assert!(SPEC.lines().all(|line| spec.text().lines().any(|now| now == line)));
}

#[test]
fn a_path_parameter_is_always_required() {
    let mut spec = spec(SPEC);
    add(&mut spec, &key(), new(Level::Path, "room", "path")).unwrap();
    let added = spec.get(&at("/paths/~1cats~1{catId}/parameters/1/required"));
    assert_eq!(added, Some(&json!(true)));
}

#[test]
fn the_same_name_and_place_is_refused() {
    let mut spec = spec(SPEC);
    let refused = add(&mut spec, &key(), new(Level::Endpoint, "limit", "query")).unwrap();
    assert!(matches!(refused, Outcome::Refused(_)));
    let refused = add(&mut spec, &key(), new(Level::Path, "catId", "path")).unwrap();
    assert!(matches!(refused, Outcome::Refused(_)));
    assert_eq!(spec.text(), SPEC);
}

#[test]
fn removing_the_last_one_removes_the_list() {
    let mut spec = spec(SPEC);
    remove(&mut spec, &key(), &limit()).unwrap();
    assert_eq!(spec.get(&at("/paths/~1cats~1{catId}/get/parameters")), None);
    assert!(spec.text().contains("# shared"));
}

#[test]
fn removing_a_shared_parameter_keeps_the_component() {
    let mut spec = spec(SPEC);
    remove(&mut spec, &key(), &id(Level::Path, "catId", "path")).unwrap();
    assert_eq!(spec.get(&at("/paths/~1cats~1{catId}/parameters")), None);
    assert!(spec.get(&at("/components/parameters/CatId")).is_some());
}

#[test]
fn renaming_changes_one_word() {
    let mut spec = spec(SPEC);
    rename(&mut spec, &key(), &limit(), "count").unwrap();
    assert_eq!(spec.text(), SPEC.replace("name: limit", "name: count"));
    let old = rename(&mut spec, &key(), &limit(), "other").unwrap();
    assert_eq!(old, Outcome::Gone);
}

#[test]
fn renaming_a_shared_parameter_changes_the_component() {
    let mut spec = spec(SPEC);
    rename(&mut spec, &key(), &id(Level::Path, "catId", "path"), "id").unwrap();
    assert_eq!(spec.text(), SPEC.replace("name: catId", "name: id"));
}

#[test]
fn moving_to_the_path_makes_it_required() {
    let mut spec = spec(SPEC);
    let moved = |spec: &mut Document| set_location(spec, &key(), &limit(), "path");
    spec.as_one_step(moved).unwrap();
    let parameter = spec.get(&at("/paths/~1cats~1{catId}/get/parameters/0")).unwrap();
    assert_eq!(
        (&parameter["in"], &parameter["required"]),
        (&json!("path"), &json!(true))
    );
    assert_eq!(parameter["x-note"], json!("keep"));
    assert!(spec.undo());
    assert_eq!(spec.text(), SPEC);
}
