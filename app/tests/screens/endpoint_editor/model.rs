use kitten_spec::Method;

use super::{FormModel, shorten};
use crate::screens::endpoint_editor::edits::{parameters, responses, security::SecurityMode};
use crate::screens::endpoint_editor::place::Level;
use crate::state::OperationKey;
use crate::support::{at, get_cat, spec};

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats/{catId}:
    parameters:
      - $ref: '#/components/parameters/CatId'
      - { name: lang, in: header, schema: { type: string } }
    get:
      tags: [cats, 3]
      parameters:
        - { name: lang, in: header, required: true, schema: { type: string, nullable: true }, example: en }
        - $ref: '#/components/parameters/Nowhere'
        - { description: No name }
      requestBody: { $ref: '#/components/requestBodies/Cat' }
      responses:
        x-note: 1
        '200': { $ref: '#/components/responses/Cat' }
        '404': { description: Missing }
components:
  parameters:
    CatId: { name: catId, in: path, required: true, schema: { type: string } }
  requestBodies:
    Cat: { required: true, content: { application/json: { schema: { $ref: '#/components/schemas/Cat' } } } }
  responses:
    Cat: { description: A cat, content: { application/json: {} } }
  schemas:
    Cat: { type: object }
";

fn read(text: &str) -> FormModel {
    FormModel::read(&spec(text), &get_cat()).unwrap()
}

#[test]
fn shared_and_path_parameters_say_where_they_come_from() {
    let rows = read(SPEC).parameters;
    let summary: Vec<_> = rows
        .iter()
        .map(|row| (row.id.name.as_str(), row.id.level, row.shared.as_deref(), row.required))
        .collect();
    let expected = [
        ("catId", Level::Path, Some("CatId"), true),
        ("lang", Level::Endpoint, None, true),
        ("", Level::Endpoint, None, false),
        ("", Level::Endpoint, None, false),
    ];
    assert_eq!(summary, expected);
    assert!(rows[1].problem.is_none() && rows[2].problem.is_some() && rows[3].problem.is_some());
    assert_eq!(
        (rows[1].example.as_str(), rows[1].schema.may_be_null),
        ("en", Some(true))
    );
}

#[test]
fn bodies_and_responses_name_their_component() {
    let model = read(SPEC);
    let body = model.body.as_ref().unwrap();
    assert_eq!((body.shared.as_deref(), body.required), (Some("Cat"), true));
    assert_eq!(body.content[0].schema.referenced.as_deref(), Some("Cat"));
    assert_eq!(model.responses.len(), 2);
    assert_eq!(model.responses[0].shared.as_deref(), Some("Cat"));
    assert_eq!(model.responses[0].description, "A cat");
    assert_eq!(model.responses[1].shared, None);
    assert_eq!(model.security.mode, SecurityMode::Inherited);
    assert_eq!(model.tags, ["cats"]);
}

#[test]
fn an_open_row_follows_its_new_name() {
    let mut spec = spec(SPEC);
    let before = FormModel::read(&spec, &get_cat()).unwrap();
    let id = before.parameters[1].id.clone();
    parameters::rename(&mut spec, &get_cat(), &id, "language").unwrap();
    responses::set_status(&mut spec, &get_cat(), "404", "410").unwrap();
    let after = FormModel::read(&spec, &get_cat()).unwrap();
    let followed = after.follow_response(&before, "404");
    assert_eq!(followed.as_deref(), Some("410"));
    spec.remove(&at("/paths/~1cats~1{catId}/get/responses/410")).unwrap();
    let removed = FormModel::read(&spec, &get_cat()).unwrap();
    assert_eq!(removed.follow_response(&after, "410"), None);
}

#[test]
fn an_open_parameter_follows_its_new_name() {
    let text = SPEC.replace("      - { name: lang, in: header, schema: { type: string } }\n", "");
    let mut spec = spec(&text);
    let before = FormModel::read(&spec, &get_cat()).unwrap();
    let id = before.parameters[1].id.clone();
    parameters::rename(&mut spec, &get_cat(), &id, "language").unwrap();
    let after = FormModel::read(&spec, &get_cat()).unwrap();
    assert_eq!(after.follow_parameter(&before, &id).unwrap().name, "language");
    assert_eq!(
        after.follow_parameter(&before, &before.parameters[0].id).unwrap().name,
        "catId"
    );
}

#[test]
fn a_missing_endpoint_has_no_form() {
    let key = OperationKey::new(Method::Post, "/cats/{catId}");
    assert_eq!(FormModel::read(&spec(SPEC), &key), None);
}

#[test]
fn strange_shapes_are_read_without_panicking() {
    for shape in [
        "[]",
        "7",
        "{ parameters: 1, responses: [], tags: {}, requestBody: 3, security: x }",
    ] {
        let text = format!("openapi: 3.1.0\npaths:\n  /cats/{{catId}}:\n    get: {shape}\n");
        let _ = FormModel::read(&spec(&text), &get_cat());
    }
    let loops = SPEC.replace(
        "CatId: { name: catId, in: path, required: true, schema: { type: string } }",
        "CatId: { $ref: '#/components/parameters/CatId' }",
    );
    assert!(read(&loops).parameters[0].problem.is_some());
}

#[test]
fn long_text_is_cut_to_one_short_line() {
    assert_eq!(shorten("one\ntwo"), "one");
    assert!(shorten(&"é".repeat(5000)).chars().count() < 250);
}
