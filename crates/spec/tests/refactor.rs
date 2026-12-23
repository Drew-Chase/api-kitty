use serde_json::json;

use crate::{
    Document, Format, Method, SpecError,
    whisker_cafe::{JSON, YAML, at, json, yaml},
};

#[test]
fn renaming_a_schema_updates_every_reference() {
    let mut document = yaml();
    document.rename_schema("Problem", "Trouble").unwrap();
    let expected = YAML
        .replace("schemas/Problem'", "schemas/Trouble'")
        .replace("    Problem:", "    Trouble:");
    assert_eq!(document.text(), expected);
    assert!(document.undo());
    assert_eq!(document.text(), YAML);

    let mut document = json();
    document.rename_schema("Cat", "Feline").unwrap();
    let expected = JSON
        .replace("schemas/Cat\"", "schemas/Feline\"")
        .replace("      \"Cat\": {", "      \"Feline\": {");
    assert_eq!(document.text(), expected);
}

#[test]
fn renaming_a_schema_follows_discriminators_and_anchors() {
    let text = "components:\n  schemas:\n    A: {type: object}\n    B: &b\n      items: {$ref: '#/components/schemas/A/x'}\n      discriminator:\n        mapping: {one: A, two: '#/components/schemas/A'}\n    C: *b\n";
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    document.rename_schema("A", "Z").unwrap();
    let expected = text
        .replace("    A:", "    Z:")
        .replace("schemas/A", "schemas/Z")
        .replace("one: A", "one: Z");
    assert_eq!(document.text(), expected);
}

#[test]
fn schema_names_are_checked() {
    let mut document = yaml();
    assert!(matches!(
        document.rename_schema("Cat", "Mood"),
        Err(SpecError::AlreadyExists(_))
    ));
    assert!(matches!(
        document.rename_schema("Cat", "a b"),
        Err(SpecError::InvalidSchemaName(_))
    ));
    assert!(matches!(
        document.rename_schema("Dog", "Cat"),
        Err(SpecError::NotFound(_))
    ));
    assert_eq!(document.text(), YAML);
}

#[test]
fn an_added_operation_has_no_problems() {
    let mut document = yaml();
    let pointer = document.add_operation("/toys/{toyId}", Method::Get).unwrap();
    assert_eq!(pointer, at("/paths/~1toys~1{toyId}/get"));
    let only_404_is_missing = document.problems();
    assert_eq!(only_404_is_missing.len(), 1);
    assert_eq!(document.operation(&pointer).unwrap().parameters[0].name, "toyId");
    let again = document.add_operation("/toys/{toyId}", Method::Get);
    assert!(matches!(again, Err(SpecError::AlreadyExists(_))));
    assert!(matches!(
        document.add_operation("toys", Method::Get),
        Err(SpecError::InvalidPath(_))
    ));
    let pointer = document.add_operation("/cats/{catId}", Method::Delete).unwrap();
    assert_eq!(document.get(&pointer.child("parameters")), None);
}

#[test]
fn changing_the_method_or_path_keeps_comments() {
    let mut document = yaml();
    let put = at("/paths/~1visits~1{visitId}/put");
    let patch = document
        .move_operation(&put, "/visits/{visitId}", Method::Patch)
        .unwrap();
    assert_eq!(document.text(), YAML.replace("    put:", "    patch:"));
    assert!(document.undo());

    let treats = at("/paths/~1treats/get");
    document.move_operation(&treats, "/snacks", Method::Post).unwrap();
    let expected = YAML.replace("  /treats:\n    get:", "  /snacks:\n    post:");
    assert_eq!(document.text(), expected);
    assert!(document.get(&patch).is_none());
}

#[test]
fn moving_between_paths_carries_the_source_text() {
    let mut document = yaml();
    let put = at("/paths/~1visits~1{visitId}/put");
    let before = document.get(&put).unwrap().clone();
    let moved = document
        .move_operation(&put, "/bookings/{visitId}", Method::Put)
        .unwrap();
    assert_eq!(document.get(&moved), Some(&before));
    assert_eq!(document.get(&put), None);
    let start = YAML.find("    # The front desk calls").unwrap();
    let end = YAML.find("    delete:\n").unwrap();
    let carried = &YAML[start..end];
    assert!(
        document
            .text()
            .contains(&format!("  /bookings/{{visitId}}:\n{carried}"))
    );
    assert!(document.undo());
    assert_eq!(document.text(), YAML);

    let mut document = json();
    let moved = document
        .move_operation(&put, "/bookings/{visitId}", Method::Put)
        .unwrap();
    assert_eq!(document.get(&moved), Some(&before));
}

#[test]
fn moving_the_last_operation_removes_its_path() {
    let mut document = yaml();
    document
        .move_operation(&at("/paths/~1treats/get"), "/cats", Method::Put)
        .unwrap();
    assert_eq!(document.get(&at("/paths/~1treats")), None);
    assert_eq!(
        document.get(&at("/paths/~1cats/put/operationId")),
        Some(&json!("listTreats"))
    );
    assert!(
        document
            .text()
            .contains("          description: >-\n            Every treat\n")
    );
}

#[test]
fn only_operations_can_be_moved() {
    let mut document = yaml();
    let refused = document.move_operation(&at("/paths/~1cats"), "/a", Method::Get);
    assert!(matches!(refused, Err(SpecError::NotAnOperation(_))));
    let missing = document.move_operation(&at("/paths/~1cats/head"), "/a", Method::Get);
    assert!(matches!(missing, Err(SpecError::NotFound(_))));
    let taken = document.move_operation(&at("/paths/~1cats/get"), "/treats", Method::Get);
    assert!(matches!(taken, Err(SpecError::AlreadyExists(_))));
}

#[test]
fn operations_are_not_written_beside_a_shared_path() {
    let text = "openapi: 3.1.0\npaths:\n  /a:\n    $ref: '#/components/pathItems/x'\n  /b:\n    $ref: 'other.yaml#/b'\n  /c:\n    get: {responses: {}}\ncomponents:\n  pathItems:\n    x:\n      get: {responses: {}}\n";
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    let shared = at("/components/pathItems/x/get");
    let taken = document.add_operation("/a", Method::Get).unwrap_err();
    assert!(matches!(taken, SpecError::AlreadyExists(at) if at == shared));
    let refused = document.add_operation("/a", Method::Post).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "/a takes its operations from #/components/pathItems/x, which other paths may use too. Add the operation there instead."
    );
    let elsewhere = document.add_operation("/b", Method::Post);
    assert!(matches!(elsewhere, Err(SpecError::SharedPath { .. })));
    let get = at("/paths/~1c/get");
    let taken = document.move_operation(&get, "/a", Method::Get);
    assert!(matches!(taken, Err(SpecError::AlreadyExists(_))));
    let refused = document.move_operation(&get, "/a", Method::Put);
    assert!(matches!(refused, Err(SpecError::SharedPath { .. })));
    assert_eq!(document.text(), text);
}

const SHARED_PARAMETERS: &str = "openapi: 3.1.0
paths:
  /a/{id}:
    # Used by every method
    parameters:
      - {name: id, in: path, required: true} # id
    get:
      responses:
        '200': {description: ok}
        '404': {description: no}
    # Changes it
    put:
      responses:
        '200': {description: ok}
        '404': {description: no}
";

#[test]
fn moving_to_a_new_path_brings_the_shared_parameters() {
    let mut document = Document::parse(SHARED_PARAMETERS, Format::Yaml).unwrap();
    let before = document.problems().len();
    let moved = document
        .move_operation(&at("/paths/~1a~1{id}/put"), "/b/{id}", Method::Patch)
        .unwrap();
    let (kept, put) = SHARED_PARAMETERS.split_once("    # Changes it\n").unwrap();
    let start = kept.find("    # Used by").unwrap();
    let end = kept.find("    get:").unwrap();
    let parameters = &kept[start..end];
    let put = put.replace("put:", "patch:");
    assert_eq!(
        document.text(),
        format!("{kept}  /b/{{id}}:\n{parameters}    # Changes it\n{put}")
    );
    assert_eq!(document.operation(&moved).unwrap().parameters.len(), 1);
    assert_eq!(document.problems().len(), before);
    assert!(document.undo());
    assert_eq!(document.text(), SHARED_PARAMETERS);
}

#[test]
fn moving_an_operation_updates_references_into_it() {
    let text = "openapi: 3.0.3\npaths:\n  /a:\n    parameters: []\n    get:\n      responses:\n        '200': {content: {a/b: {schema: {type: string}}}}\n        default: {$ref: '#/paths/~1a/get/responses/200'} # own\n    put: {x: {$ref: '#/paths/~1a/get/responses/200'}}\n  /b:\n    get: {x: {$ref: '#/paths/~1a/get/responses/200/content/a~1b/schema'}, y: {$ref: '#/paths/~1a/parameters/0'}}\n";
    let get = at("/paths/~1a/get");
    let targets = |document: &Document, start: &str| document.text().matches(start).count();

    let mut document = Document::parse(text, Format::Yaml).unwrap();
    document.move_operation(&get, "/a", Method::Post).unwrap();
    let expected = text.replace("~1a/get", "~1a/post").replacen("    get:", "    post:", 1);
    assert_eq!(document.text(), expected);

    let mut document = Document::parse(text, Format::Yaml).unwrap();
    document.move_operation(&get, "/c/{id}", Method::Post).unwrap();
    assert_eq!(targets(&document, "'#/paths/~1c~1%7Bid%7D/post/responses/200"), 3);
    assert_eq!(targets(&document, "'#/paths/~1a/parameters/0'"), 1);
    assert_eq!(targets(&document, "~1a/get"), 0);

    let mut document = Document::parse(text, Format::Yaml).unwrap();
    document.remove(&at("/paths/~1a/put")).unwrap();
    document.move_operation(&get, "/c", Method::Post).unwrap();
    assert_eq!(targets(&document, "'#/paths/~1c/post/responses/200"), 2);
    assert_eq!(targets(&document, "'#/paths/~1c/parameters/0'"), 1);
    assert_eq!(targets(&document, "~1a"), 0);
}
