use kitten_spec::{Document, Format, Method};
use serde_json::{Value, json};

use super::{write_flag, write_text};
use crate::screens::endpoint_editor::edits::Outcome;
use crate::screens::endpoint_editor::place::{Part, Place};
use crate::state::OperationKey;
use crate::support::spec;

const SPEC: &str = "\
openapi: 3.0.3
# Keep me
paths:
  /cats:
    get:   # odd   spacing
      summary:   'List cats'   # why
      x-owner:  { team:  cats }
      deprecated: true
      responses: { '200': {description: OK} }
info: {title: \"Cats\",   version: '1'}
";

fn endpoint() -> Place {
    Place::new(&OperationKey::new(Method::Get, "/cats"), Part::Endpoint)
}

fn write(spec: &mut Document, field: &str, before: Option<Value>, after: Option<&str>) -> Outcome {
    write_text(spec, &endpoint(), field, before.as_ref(), after.map(str::to_owned)).unwrap()
}

#[test]
fn only_the_edited_line_changes() {
    let mut spec = spec(SPEC);
    assert_eq!(
        write(&mut spec, "summary", Some(json!("List cats")), Some("All cats")),
        Outcome::Done
    );
    let changed: Vec<_> = SPEC.lines().zip(spec.text().lines()).filter(|(a, b)| a != b).collect();
    assert_eq!(changed.len(), 1);
    assert!(changed[0].1.contains("All cats") && changed[0].1.contains("# why"));
}

#[test]
fn windows_line_endings_stay() {
    let mut spec = spec(&SPEC.replace('\n', "\r\n"));
    write(&mut spec, "description", None, Some("Every cat"));
    assert_eq!(spec.text().matches('\n').count(), spec.text().matches("\r\n").count());
    let rest = spec.text().replace("\r\n", "\n");
    let rest: String = rest
        .lines()
        .filter(|line| !line.contains("Every cat"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(rest, SPEC);
}

#[test]
fn an_emptied_field_is_removed() {
    let mut spec = spec(SPEC);
    assert_eq!(
        write(&mut spec, "summary", Some(json!("List cats")), None),
        Outcome::Done
    );
    assert!(!spec.text().contains("summary"));
    assert!(spec.text().contains("x-owner:  { team:  cats }"));
}

#[test]
fn an_edit_made_meanwhile_is_kept() {
    let mut spec = spec(SPEC);
    let outcome = write(&mut spec, "summary", Some(json!("What the form saw")), Some("Mine"));
    assert_eq!(outcome, Outcome::ChangedElsewhere);
    assert_eq!(spec.text(), SPEC);
}

#[test]
fn a_removed_endpoint_is_not_brought_back() {
    let mut spec = spec("openapi: 3.0.3\npaths: {}\n");
    assert_eq!(write(&mut spec, "summary", None, Some("Mine")), Outcome::Gone);
    assert!(!spec.is_dirty());
}

#[test]
fn turning_a_flag_off_removes_it() {
    let mut spec = spec(SPEC);
    write_flag(&mut spec, &endpoint(), "deprecated", false).unwrap();
    assert_eq!(spec.text(), SPEC.replace("      deprecated: true\n", ""));
    let off = spec.text().to_owned();
    write_flag(&mut spec, &endpoint(), "deprecated", false).unwrap();
    assert_eq!(spec.text(), off);
}

#[test]
fn json_files_keep_their_layout() {
    let text = "{\n\t\"openapi\": \"3.1.0\",\n\t\"paths\": { \"/cats\": { \"get\": { \"summary\": \"Old\" ,\"x-a\":1 } } }\n}\n";
    let mut spec = Document::parse(text, Format::Json).unwrap();
    write(&mut spec, "summary", Some(json!("Old")), Some("New"));
    assert_eq!(spec.text(), text.replace("Old", "New"));
}

#[test]
fn a_syntax_error_stops_the_edit() {
    let mut spec = spec(SPEC);
    spec.set_text(format!("{SPEC}\n  - [broken"));
    let edited = write_text(
        &mut spec,
        &endpoint(),
        "summary",
        Some(&json!("List cats")),
        Some("Mine".into()),
    );
    assert!(edited.is_err());
}
