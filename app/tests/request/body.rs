use kitten_spec::Method;

use super::{BodyKind, BodySource, fill_body};
use crate::request::FormValue;
use crate::support::{operation, spec};

const UPLOAD: &str = "\
openapi: 3.1.0
info: { title: Upload, version: '1' }
paths:
  /photos:
    post:
      requestBody:
        content:
          multipart/form-data:
            schema:
              type: object
              properties:
                caption: { type: string, example: Asleep }
                photo: { type: string, format: binary }
          application/json:
            schema: { type: object, properties: { caption: { type: string, example: Asleep } } }
            examples:
              nap: { value: { caption: Napping } }
      responses: {}
";

#[test]
fn the_content_type_decides_the_kind_of_body() {
    assert_eq!(BodyKind::of("application/problem+json; charset=utf-8"), BodyKind::Text);
    assert_eq!(BodyKind::of("text/csv"), BodyKind::Text);
    assert_eq!(BodyKind::of("application/x-www-form-urlencoded"), BodyKind::UrlEncoded);
    assert_eq!(BodyKind::of("multipart/form-data"), BodyKind::Multipart);
    assert_eq!(BodyKind::of("image/png"), BodyKind::File);
}

#[test]
fn fills_json_from_an_example_or_the_schema() {
    let spec = spec(UPLOAD);
    let operation = operation(&spec, Method::Post, "/photos");
    let named = fill_body(
        &spec,
        &operation,
        "application/json",
        &BodySource::Example("nap".to_owned()),
    );
    let made = fill_body(&spec, &operation, "application/json", &BodySource::Schema);
    assert_eq!(named.text, "{\n  \"caption\": \"Napping\"\n}");
    assert_eq!(made.text, "{\n  \"caption\": \"Asleep\"\n}");
}

#[test]
fn form_fields_know_which_ones_are_files() {
    let spec = spec(UPLOAD);
    let operation = operation(&spec, Method::Post, "/photos");
    let body = fill_body(&spec, &operation, "multipart/form-data", &BodySource::Schema);
    assert!(matches!(&body.fields[0].value, FormValue::Text(text) if text == "Asleep"));
    assert!(matches!(&body.fields[1].value, FormValue::File(_)));
}
