use kitten_spec::Method;
use serde_json::json;

use super::{SchemaHolder, add_body, add_type, remove_body, remove_type, set_schema};
use crate::screens::endpoint_editor::edits::Outcome;
use crate::screens::endpoint_editor::place::{Level, ParameterId, Part, Place};
use crate::state::OperationKey;
use crate::support::{at, spec};

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats:
    post:
      parameters:
        - name: filter
          in: query
          content: { application/json: { schema: { type: object } } }
      requestBody:
        $ref: '#/components/requestBodies/Cat'
      responses:
        '200':
          description: OK
          content:
            application/json:
              schema: { type: string } # plain
              x-a: 1
components:
  requestBodies:
    Cat:
      content:
        application/json: {}
";

fn key() -> OperationKey {
    OperationKey::new(Method::Post, "/cats")
}

fn response() -> Place {
    Place::new(&key(), Part::Response("200".into()))
}

fn holder(place: Place, content_type: Option<&str>) -> SchemaHolder {
    SchemaHolder {
        place,
        content_type: content_type.map(str::to_owned),
    }
}

#[test]
fn a_schema_changes_in_place() {
    let mut spec = spec(SPEC);
    let holder = holder(response(), Some("application/json"));
    let before = json!({ "type": "string" });
    set_schema(&mut spec, &holder, Some(&before), json!({ "type": "integer" })).unwrap();
    assert_eq!(spec.text(), SPEC.replace("type: string", "type: integer"));
    let stale = set_schema(&mut spec, &holder, Some(&before), json!({})).unwrap();
    assert_eq!(stale, Outcome::ChangedElsewhere);
}

#[test]
fn a_shared_body_is_edited_where_it_lives() {
    let mut spec = spec(SPEC);
    let holder = holder(Place::new(&key(), Part::Body), Some("application/json"));
    let written = at("/components/requestBodies/Cat/content/application~1json/schema");
    assert_eq!(holder.pointer(&spec), Some(written.clone()));
    set_schema(&mut spec, &holder, None, json!({ "type": "object" })).unwrap();
    assert!(spec.get(&written).is_some());
    assert!(spec.text().contains("$ref: '#/components/requestBodies/Cat'"));
}

#[test]
fn a_parameter_may_keep_its_schema_in_its_content() {
    let id = ParameterId {
        level: Level::Endpoint,
        index: 0,
        name: "filter".into(),
        location: "query".into(),
    };
    let holder = holder(Place::new(&key(), Part::Parameter(id)), None);
    let expected = at("/paths/~1cats/post/parameters/0/content/application~1json/schema");
    assert_eq!(holder.pointer(&spec(SPEC)), Some(expected));
}

#[test]
fn a_body_is_added_and_removed_whole() {
    let mut spec = spec(SPEC);
    assert_eq!(add_body(&mut spec, &key()).unwrap(), Outcome::ChangedElsewhere);
    remove_body(&mut spec, &key()).unwrap();
    assert_eq!(spec.get(&at("/paths/~1cats/post/requestBody")), None);
    assert!(spec.get(&at("/components/requestBodies/Cat")).is_some());
    add_body(&mut spec, &key()).unwrap();
    let required = spec.get(&at("/paths/~1cats/post/requestBody/required"));
    assert_eq!(required, Some(&json!(true)));
}

#[test]
fn content_types_are_checked() {
    let mut spec = spec(SPEC);
    for wrong in ["json", "application/json", "/", "a/"] {
        assert!(matches!(
            add_type(&mut spec, &response(), wrong).unwrap(),
            Outcome::Refused(_)
        ));
    }
    assert_eq!(spec.text(), SPEC);
    assert_eq!(add_type(&mut spec, &response(), "text/plain").unwrap(), Outcome::Done);
    remove_type(&mut spec, &response(), "text/plain").unwrap();
    assert_eq!(spec.text(), SPEC);
}

#[test]
fn an_empty_content_is_removed_from_a_response_but_not_a_body() {
    let mut spec = spec(SPEC);
    remove_type(&mut spec, &response(), "application/json").unwrap();
    assert_eq!(spec.get(&at("/paths/~1cats/post/responses/200/content")), None);
    let body = Place::new(&key(), Part::Body);
    let refused = remove_type(&mut spec, &body, "application/json").unwrap();
    assert!(matches!(refused, Outcome::Refused(_)));
}
