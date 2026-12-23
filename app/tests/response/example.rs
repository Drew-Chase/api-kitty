use std::time::Duration;

use kitten_http::{Bytes, HttpResponse, Secret};
use kitten_spec::Document;
use serde_json::json;

use super::{ExampleError, SavedExample, write_example};
use crate::request::Redactor;
use crate::response::Answer;
use crate::support::{SPEC, at, get_cat, snapshot, spec};

fn answer(status: u16, body: &'static str) -> Answer {
    let response = HttpResponse {
        status,
        reason: "Teapot".to_owned(),
        headers: vec![("content-type".to_owned(), "application/json; charset=utf-8".to_owned())],
        body: Bytes::from_static(body.as_bytes()),
        truncated: false,
        elapsed: Duration::ZERO,
        final_url: String::new(),
    };
    let redactor = Redactor::new(&[Secret::new("s3cret")]);
    Answer::read(&snapshot(SPEC), &get_cat(), response, redactor)
}

fn save(spec: &mut Document, answer: &Answer, name: &str) -> Result<SavedExample, ExampleError> {
    write_example(spec, &get_cat(), answer, name)
}

#[test]
fn adds_an_example_to_the_described_response() {
    let mut spec = spec(SPEC);
    let saved = save(&mut spec, &answer(200, "{\"name\":\"Mochi\"}"), "mochi").unwrap();
    assert_eq!(spec.get(&saved.pointer), Some(&json!({ "value": { "name": "Mochi" } })));
    assert!(!saved.hid_secrets);
    assert!(spec.text().contains("# local"));
    let again = save(&mut spec, &answer(200, "{}"), "mochi");
    assert!(matches!(again, Err(ExampleError::NameTaken(_))));
}

#[test]
fn describes_a_response_the_spec_did_not_have() {
    let mut spec = spec(SPEC);
    save(&mut spec, &answer(418, "{}"), "teapot").unwrap();
    let response = spec.get(&at("/paths/~1cats~1{catId}/get/responses/418")).unwrap();
    assert_eq!(response["description"], "Teapot");
    assert_eq!(
        response["content"]["application/json"]["examples"]["teapot"]["value"],
        json!({})
    );
}

#[test]
fn a_single_example_becomes_a_named_one() {
    let mut spec = spec(SPEC);
    let media = at("/paths/~1cats~1{catId}/get/responses/200/content/application~1json");
    spec.set(&media.child("example"), json!({ "name": "Old" })).unwrap();
    save(&mut spec, &answer(200, "{}"), "new").unwrap();
    let media = spec.get(&media).unwrap();
    assert!(media.get("example").is_none());
    assert_eq!(
        media["examples"],
        json!({ "default": { "value": { "name": "Old" } }, "new": { "value": {} } })
    );
}

#[test]
fn echoed_secrets_stay_out_of_the_spec() {
    let mut spec = spec(SPEC);
    let saved = save(&mut spec, &answer(200, "{\"name\":\"is s3cret\"}"), "echo").unwrap();
    assert!(saved.hid_secrets);
    assert!(!spec.text().contains("s3cret"));
}

#[test]
fn refuses_responses_that_make_no_example() {
    let mut spec = spec(SPEC);
    assert!(matches!(
        save(&mut spec, &answer(200, ""), "a"),
        Err(ExampleError::NoBody)
    ));
    assert!(matches!(
        save(&mut spec, &answer(200, "{}"), " "),
        Err(ExampleError::NoName)
    ));
    let mut cut = answer(200, "{}");
    cut.response.truncated = true;
    assert!(matches!(save(&mut spec, &cut, "a"), Err(ExampleError::Truncated)));
}

#[test]
fn secrets_the_app_has_never_seen_stay_out_of_the_spec() {
    let mut spec = spec(SPEC);
    let body = "{\"name\":\"Mochi\",\"access_token\":\"eyJabc\",\"more\":[{\"clientSecret\":77001}],\"token\":null}";
    let saved = save(&mut spec, &answer(200, body), "login").unwrap();
    assert!(saved.hid_secrets);
    let expected = json!({
        "name": "Mochi", "access_token": "hidden", "more": [{ "clientSecret": "hidden" }], "token": null
    });
    assert_eq!(spec.get(&saved.pointer).unwrap()["value"], expected);
}

#[test]
fn a_text_body_that_may_hold_a_secret_is_left_out() {
    let mut spec = spec(SPEC);
    let mut form = answer(200, "access_token=eyJabc&expires_in=60");
    form.response.headers = vec![(
        "content-type".to_owned(),
        "application/x-www-form-urlencoded".to_owned(),
    )];
    assert!(save(&mut spec, &form, "form").unwrap().hid_secrets);
    assert!(!spec.text().contains("eyJabc"));
    assert!(
        !save(&mut spec, &answer(200, "\"plain words\""), "words")
            .unwrap()
            .hid_secrets
    );
}

#[test]
fn known_secrets_are_hidden_in_keys_and_numbers() {
    let mut spec = spec(SPEC);
    let redactor = Redactor::new(&[Secret::new("sk-live-123"), Secret::new("12345678")]);
    let body = "{\"keys\":{\"sk-live-123\":{\"a\":1},\"x sk-live-123\":2,\"hidden\":3},\"pin\":12345678}";
    let mut answer = answer(200, body);
    answer.redactor = redactor;
    let saved = save(&mut spec, &answer, "keys").unwrap();
    assert!(saved.hid_secrets);
    let expected = json!({
        "keys": { "hidden": { "a": 1 }, "x hidden": 2, "hidden 2": 3 }, "pin": "hidden"
    });
    assert_eq!(spec.get(&saved.pointer).unwrap()["value"], expected);
}

#[test]
fn earlier_examples_survive_beside_a_single_one() {
    let mut spec = spec(&SPEC.replace(
        "              schema: { $ref: '#/components/schemas/Cat' }\n  /visits:",
        "              schema: { $ref: '#/components/schemas/Cat' } # the cat\n              example: { name: Single }\n              examples:\n                default: { value: { name: First } } # keep\n                linked: { externalValue: 'https://whisker.example/cat.json' }\n  /visits:",
    ));
    for taken in ["default", "linked", "default 2"] {
        let refused = save(&mut spec, &answer(200, "{}"), taken);
        assert!(matches!(refused, Err(ExampleError::NameTaken(_))), "{taken}");
    }
    let saved = save(&mut spec, &answer(200, "{}"), "new").unwrap();
    let media = spec
        .get(&at(
            "/paths/~1cats~1{catId}/get/responses/200/content/application~1json",
        ))
        .unwrap();
    assert!(media.get("example").is_none());
    let expected = json!({
        "default": { "value": { "name": "First" } },
        "linked": { "externalValue": "https://whisker.example/cat.json" },
        "default 2": { "value": { "name": "Single" } },
        "new": { "value": {} }
    });
    assert_eq!(media["examples"], expected);
    assert_eq!(spec.get(&saved.pointer), Some(&json!({ "value": {} })));
    assert!(spec.text().contains("# the cat") && spec.text().contains("# keep"));
}

#[test]
fn examples_that_are_not_a_map_are_left_alone() {
    let mut spec = spec(SPEC);
    let media = at("/paths/~1cats~1{catId}/get/responses/200/content/application~1json");
    spec.set(&media.child("examples"), json!([{ "name": "Old" }])).unwrap();
    let before = spec.text().to_owned();
    let refused = save(&mut spec, &answer(200, "{}"), "new");
    assert!(matches!(refused, Err(ExampleError::UnreadableExamples)));
    assert_eq!(spec.text(), before);
}
