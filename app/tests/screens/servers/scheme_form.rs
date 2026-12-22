use kitten_spec::{Document, ParameterLocation, SpecError};

use super::{SchemeForm, SchemeType, remove_scheme};
use crate::support::spec;

const SPEC: &str = "\
openapi: 3.0.3
info: { title: Whiskers, version: '1' }
security:
  - cafeToken: []
paths:
  /cats:
    get:
      security:
        - cafeToken: [] # guests too
      responses: {}
components:
  securitySchemes:
    cafeToken:
      type: http
      scheme: bearer # for staff
      x-team: cafe
";

fn form(document: &Document) -> SchemeForm {
    SchemeForm::of(&document.security_schemes()[0]).unwrap()
}

fn saved(change: impl FnOnce(&mut SchemeForm)) -> Document {
    let mut document = spec(SPEC);
    let before = form(&document);
    let mut after = before.clone();
    change(&mut after);
    document.as_one_step(|document| after.save(document, &before)).unwrap();
    document
}

#[test]
fn saving_without_changes_writes_nothing() {
    assert_eq!(saved(|_| {}).text(), SPEC);
}

#[test]
fn renaming_follows_the_requirements_in_one_step() {
    let mut document = saved(|form| form.name = "staffToken".to_owned());
    assert_eq!(document.text(), SPEC.replace("cafeToken", "staffToken"));
    assert!(document.undo());
    assert_eq!(document.text(), SPEC);
}

#[test]
fn a_new_type_replaces_only_its_own_fields() {
    let document = saved(|form| {
        form.kind = SchemeType::ApiKey;
        form.location = ParameterLocation::Query;
        form.parameter = "key".to_owned();
    });
    assert!(document.text().contains("x-team: cafe"));
    assert!(!document.text().contains("scheme: bearer"));
    let changed = form(&document);
    assert_eq!(changed.kind, SchemeType::ApiKey);
    assert_eq!(changed.parameter, "key");
    assert_eq!(changed.location, ParameterLocation::Query);
}

#[test]
fn adding_and_removing_leave_the_rest_alone() {
    let mut document = spec(SPEC);
    let new = SchemeForm {
        name: "login".to_owned(),
        kind: SchemeType::Basic,
        ..SchemeForm::default()
    };
    new.add(&mut document).unwrap();
    assert!(document.text().starts_with(SPEC));
    assert!(matches!(new.add(&mut document), Err(SpecError::AlreadyExists(_))));
    remove_scheme(&mut document, "login").unwrap();
    assert_eq!(document.text(), SPEC);
}

#[test]
fn names_and_parameters_are_checked() {
    let mut new = SchemeForm {
        name: "two words".to_owned(),
        ..SchemeForm::default()
    };
    assert!(new.check().is_err());
    new.name = "partnerKey".to_owned();
    assert!(new.check().is_err());
    new.parameter = "X-Partner".to_owned();
    assert!(new.check().is_ok());
}
