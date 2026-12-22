use serde_json::{Value, json};

use super::{ExampleSet, Source, prepare};
use crate::support::snapshot;

const SPEC: &str = "\
openapi: 3.1.0
info: { title: Cafe, version: '1' }
paths:
  /cats:
    get:
      responses:
        '200':
          description: Cats
          content:
            application/json:
              schema: { $ref: '#/components/schemas/Cat' }
              examples:
                mochi: { value: { name: Mochi } }
                broken: { value: { name: 3 } }
components:
  schemas:
    Cat:
      type: object
      required: [name]
      properties: { name: { type: string } }
    Mood: { type: string, examples: [playful, 4] }
    Node:
      type: object
      required: [next]
      properties: { next: { $ref: '#/components/schemas/Node' } }
    Never: false
";

fn labels(set: &ExampleSet) -> Vec<String> {
    set.prepared.choices.iter().map(Source::label).collect()
}

fn value(set: &ExampleSet) -> Value {
    serde_json::from_str(set.text.text()).unwrap()
}

#[test]
fn an_example_from_the_spec_comes_first() {
    let set = prepare(&snapshot(SPEC), "Cat", None).unwrap();
    assert_eq!(labels(&set), ["mochi", "broken", "Generated example"]);
    assert_eq!(value(&set), json!({"name": "Mochi"}));
    assert_eq!(set.prepared.problem, None);
}

#[test]
fn a_wrong_example_says_what_is_wrong() {
    let snapshot = snapshot(SPEC);
    let choices = prepare(&snapshot, "Cat", None).unwrap().prepared.choices;
    let set = prepare(&snapshot, "Cat", choices.get(1)).unwrap();
    assert!(set.prepared.problem.unwrap().starts_with("\"name\" "));
}

#[test]
fn a_generated_example_matches_the_schema() {
    let set = prepare(&snapshot(SPEC), "Cat", Some(&Source::Generated)).unwrap();
    assert!(value(&set)["name"].is_string());
    assert_eq!(set.prepared.problem, None);
}

#[test]
fn a_choice_that_is_gone_falls_back() {
    let set = prepare(&snapshot(SPEC), "Cat", Some(&Source::Schema(4))).unwrap();
    assert_ne!(set.prepared.source, Source::Schema(4));
}

#[test]
fn examples_written_in_the_schema_are_offered() {
    let set = prepare(&snapshot(SPEC), "Mood", None).unwrap();
    assert_eq!(
        labels(&set),
        ["Schema example", "Schema example 2", "Generated example"]
    );
}

#[test]
fn circular_and_impossible_schemas_still_end() {
    assert!(prepare(&snapshot(SPEC), "Node", None).is_some());
    assert!(
        prepare(&snapshot(SPEC), "Never", None)
            .unwrap()
            .prepared
            .problem
            .is_some()
    );
    assert!(prepare(&snapshot(SPEC), "Gone", None).is_none());
}
