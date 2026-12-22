use kitten_spec::Method;

use super::{BodyCheck, Verdict, check_body};
use crate::request::BodyDraft;
use crate::support::{operation, snapshot};

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats:
    post:
      requestBody:
        content:
          application/json:
            schema: { $ref: '#/components/schemas/Cat' }
            examples:
              mochi: { value: { name: Mochi } }
          text/plain:
            examples:
              hello: { value: Hello }
      responses: {}
components:
  schemas:
    Cat:
      type: object
      required: [name]
      properties: { name: { type: string }, age: { type: integer } }
";

fn check(content_type: &str, text: &str) -> BodyCheck {
    let snapshot = snapshot(SPEC);
    let add_cat = operation(&snapshot.document, Method::Post, "/cats");
    let body = BodyDraft {
        content_type: Some(content_type.to_owned()),
        text: text.to_owned(),
        ..BodyDraft::default()
    };
    check_body(&snapshot, &add_cat, &body)
}

#[test]
fn a_good_body_names_its_schema_and_example() {
    let found = check("application/json", "{\"name\":\"Mochi\"}");
    assert_eq!(found.verdict, Some(Verdict::Matches("Cat".to_owned())));
    assert_eq!(found.example.as_deref(), Some("mochi"));
}

#[test]
fn problems_say_where_they_are() {
    let found = check("application/json", "{\"name\":\"Mochi\",\"age\":\"two\"}");
    let Some(Verdict::Differs { title, details }) = found.verdict else {
        panic!("the body should differ");
    };
    assert_eq!(title, "1 problem with Cat");
    assert!(details[0].starts_with("age: "), "{details:?}");
    assert_eq!(found.example, None);
}

#[test]
fn broken_json_names_the_line() {
    let found = check("application/json", "{\n  \"name\": \n}");
    let Some(Verdict::NotJson(message)) = found.verdict else {
        panic!("the body should not parse");
    };
    assert!(message.starts_with("Not valid JSON on line 3"), "{message}");
}

#[test]
fn other_types_only_match_examples() {
    let found = check("text/plain", "Hello");
    assert_eq!(found.example.as_deref(), Some("hello"));
    assert_eq!(found.verdict, None);
    assert_eq!(check("image/png", ""), BodyCheck::default());
}

#[test]
fn an_empty_or_huge_body_is_not_judged() {
    assert_eq!(check("application/json", " ").verdict, None);
    assert_eq!(
        check("application/json", &"[".repeat(3 * 1024 * 1024)),
        BodyCheck::default()
    );
}
