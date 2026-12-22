use kitten_spec::{Document, SpecError};

use super::{ServerForm, VariableForm, remove_server, template_names};
use crate::support::spec;

const SPEC: &str = "\
openapi: 3.0.3
info: { title: Whiskers, version: '1' }
# Where the cafe runs
servers:
  - url: http://localhost:8080 # docker
    description: Local
    x-owner: cafe
  - url: https://{region}.whisker.example
    description: Staging
    variables:
      region:
        default: eu # most cats
        enum: [eu, us]
        x-note: kept
paths: {}
";

fn form(document: &Document, index: usize) -> ServerForm {
    ServerForm::of(&document.servers()[index])
}

fn saved(index: usize, change: impl FnOnce(&mut ServerForm)) -> Document {
    let mut document = spec(SPEC);
    let before = form(&document, index);
    let mut after = before.clone();
    change(&mut after);
    document
        .as_one_step(|document| after.save(document, index, &before))
        .unwrap();
    document
}

#[test]
fn saving_without_changes_writes_nothing() {
    assert_eq!(saved(1, |_| {}).text(), SPEC);
}

#[test]
fn only_the_changed_lines_change() {
    let document = saved(0, |form| form.url = "http://localhost:9000".to_owned());
    assert_eq!(document.text(), SPEC.replace("localhost:8080", "localhost:9000"));
    let document = saved(1, |form| form.variables[0].default = "us".to_owned());
    assert_eq!(document.text(), SPEC.replace("default: eu", "default: us"));
}

#[test]
fn renaming_a_variable_keeps_what_it_holds_and_is_one_undo_step() {
    let mut document = saved(1, |form| {
        form.variables[0].name = "area".to_owned();
        form.variables[0].allowed = "eu, us, ap".to_owned();
    });
    assert!(
        document
            .text()
            .contains("      area:\n        default: eu # most cats\n")
    );
    assert!(document.text().contains("x-note: kept"));
    assert_eq!(document.servers()[1].variables[0].allowed, ["eu", "us", "ap"]);
    assert!(document.undo());
    assert_eq!(document.text(), SPEC);
}

#[test]
fn removing_the_last_variable_removes_the_list() {
    let document = saved(1, |form| form.variables.clear());
    assert!(!document.text().contains("variables"));
    assert!(document.text().contains("x-owner: cafe"));
}

#[test]
fn a_new_server_goes_to_the_end() {
    let mut document = spec(SPEC);
    let new = ServerForm {
        url: "https://{tenant}.example".to_owned(),
        description: "Mine".to_owned(),
        variables: vec![VariableForm {
            original: None,
            name: "tenant".to_owned(),
            default: "a".to_owned(),
            allowed: String::new(),
        }],
    };
    document.as_one_step(|document| new.add(document)).unwrap();
    let added = &document.servers()[2];
    assert_eq!(added.url, "https://{tenant}.example");
    assert_eq!(added.variables[0].default, "a");
    assert!(document.text().contains("# Where the cafe runs"));
    assert!(document.undo());
    assert_eq!(document.text(), SPEC);
}

#[test]
fn the_first_server_creates_the_list() {
    let mut document = spec("openapi: 3.0.3\npaths: {}\n");
    let new = ServerForm {
        url: "http://localhost".to_owned(),
        ..ServerForm::default()
    };
    new.add(&mut document).unwrap();
    assert_eq!(document.servers()[0].url, "http://localhost");
}

#[test]
fn a_server_that_moved_is_left_alone() {
    let mut document = spec(SPEC);
    let refused = remove_server(&mut document, 0, "https://{region}.whisker.example");
    assert!(matches!(refused, Err(SpecError::NotFound(_))));
    assert_eq!(document.text(), SPEC);
    remove_server(&mut document, 0, "http://localhost:8080").unwrap();
    assert_eq!(document.servers().len(), 1);
}

#[test]
fn forms_are_checked_before_saving() {
    let document = spec(SPEC);
    let before = form(&document, 1);
    let mut wrong = before.clone();
    wrong.variables[0].default = "mars".to_owned();
    assert!(wrong.check(Some(&before)).is_err());
    wrong.variables[0].default.clear();
    assert!(wrong.check(Some(&before)).is_err());
    assert!(ServerForm::default().check(None).is_err());
    assert!(before.check(Some(&before)).is_ok());
    let names: Vec<_> = template_names("https://{a}.{b}/{}").collect();
    assert_eq!(names, ["a", "b"]);
}
