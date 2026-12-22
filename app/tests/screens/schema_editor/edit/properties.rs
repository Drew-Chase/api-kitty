use serde_json::json;

use super::super::tests::{CAFE, assert_changed, cafe, edit, parse};
use super::super::{NewType, Refusal};
use super::{NewProperty, add_property, remove_property, rename_property, set_required};
use crate::screens::schema_editor::model::kind::Kind;
use crate::support::at;

fn new_property(object: &str, name: &str, is_required: bool) -> NewProperty {
    NewProperty {
        object: at(object),
        name: name.to_owned(),
        new_type: NewType::Kind(Kind::String),
        is_required,
    }
}

const CAT: &str = "/components/schemas/Cat";
const ONLY: &str = "/components/schemas/Only";

#[test]
fn a_new_property_adds_its_lines_only() {
    let mut spec = cafe();
    let new = new_property(CAT, " color ", true);
    let added = edit(&mut spec, |spec| add_property(spec, &new)).unwrap();
    assert_eq!(added, at(CAT).child("properties").child("color"));
    assert_eq!(spec.get(&added), Some(&json!({ "type": "string" })));
    assert_eq!(
        spec.get(&at(CAT).child("required")),
        Some(&json!(["name", "mood", "color"]))
    );
    let removed = ["required: [name, mood]"];
    assert_changed(
        &mut spec,
        &removed,
        &["required: [name, mood, color]", "color:", "type: string"],
    );
}

#[test]
fn a_name_has_to_be_new() {
    let mut spec = cafe();
    let mut add = |name| edit(&mut spec, |spec| add_property(spec, &new_property(CAT, name, false)));
    assert_eq!(add("name"), Err(Refusal::PropertyExists("name".into())));
    assert_eq!(add("  "), Err(Refusal::NoName));
    let taken = edit(&mut spec, |spec| {
        rename_property(spec, &at(CAT).child("properties").child("name"), "mood")
    });
    assert_eq!(taken, Err(Refusal::PropertyExists("mood".into())));
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn renaming_follows_the_name_everywhere() {
    let mut spec = cafe();
    let name = at(CAT).child("properties").child("name");
    edit(&mut spec, |spec| rename_property(spec, &name, "nickname")).unwrap();
    assert_changed(
        &mut spec,
        &[
            "$ref: \"#/components/schemas/Cat/properties/name\"",
            "required: [name, mood]",
            "discriminator: { propertyName: name }",
            "name: # shown on the door",
        ],
        &[
            "$ref: \"#/components/schemas/Cat/properties/nickname\"",
            "required: [nickname, mood]",
            "discriminator: { propertyName: nickname }",
            "nickname: # shown on the door",
        ],
    );
}

#[test]
fn renaming_leaves_a_longer_name_alone() {
    let text = CAFE.replace("properties/name\"", "properties/names\"");
    let mut spec = parse(&text.replace("        age:", "        names:"));
    let name = at(CAT).child("properties").child("name");
    edit(&mut spec, |spec| rename_property(spec, &name, "title")).unwrap();
    assert!(spec.text().contains("Cat/properties/names\""));
}

#[test]
fn required_changes_one_line_and_goes_when_empty() {
    let mut spec = cafe();
    let mood = at(CAT).child("properties").child("mood");
    edit(&mut spec, |spec| set_required(spec, &mood, false)).unwrap();
    assert_changed(&mut spec, &["required: [name, mood]"], &["required: [name]"]);

    let mut spec = cafe();
    let one = at(ONLY).child("properties").child("one");
    edit(&mut spec, |spec| set_required(spec, &one, false)).unwrap();
    assert_changed(&mut spec, &["required:", "- one"], &[]);
}

#[test]
fn removing_a_property_removes_its_traces() {
    let mut spec = cafe();
    let mood = at(CAT).child("properties").child("mood");
    edit(&mut spec, |spec| remove_property(spec, &mood)).unwrap();
    assert_eq!(spec.get(&at(CAT).child("required")), Some(&json!(["name"])));
    assert!(spec.get(&mood).is_none());
    assert!(spec.text().contains("name: # shown on the door"));

    let one = at(ONLY).child("properties").child("one");
    let mut spec = cafe();
    edit(&mut spec, |spec| remove_property(spec, &one)).unwrap();
    assert_eq!(spec.get(&at(ONLY)), Some(&json!({})));
}

#[test]
fn an_odd_required_keyword_is_not_overwritten() {
    let text = CAFE.replace("required: [name, mood]", "required: true");
    let mut spec = parse(&text);
    let name = at(CAT).child("properties").child("name");
    let outcome = edit(&mut spec, |spec| set_required(spec, &name, true));
    assert_eq!(outcome, Err(Refusal::NotAList("required")));
    let new = new_property(CAT, "color", true);
    assert!(edit(&mut spec, |spec| add_property(spec, &new)).is_err());
    assert_eq!(spec.text(), text);
}

#[test]
fn a_property_that_is_gone_stays_gone() {
    let mut spec = cafe();
    let gone = at(CAT).child("properties").child("gone");
    assert_eq!(
        edit(&mut spec, |spec| set_required(spec, &gone, true)),
        Err(Refusal::Gone)
    );
    assert_eq!(edit(&mut spec, |spec| remove_property(spec, &gone)), Err(Refusal::Gone));
    assert_eq!(spec.text(), CAFE);
}

#[test]
fn names_are_read_as_they_are_written_in_json() {
    let json = "{\r\n\t\"openapi\": \"3.1.0\",\r\n\t\"components\": { \"schemas\": { \"A\": { \"properties\": { \"a/b\": {} } } } }\r\n}\r\n";
    let mut spec = kitten_spec::Document::parse(json, kitten_spec::Format::Json).unwrap();
    let property = at("/components/schemas/A/properties/a~1b");
    edit(&mut spec, |spec| rename_property(spec, &property, "c~d")).unwrap();
    assert_eq!(spec.text(), json.replace("a/b", "c~d"));
}

#[test]
fn renaming_finds_links_that_are_escaped_differently() {
    let mut spec = parse(&CAFE.replace("Cat/properties/name\"", "%43at/properties/n%61me\""));
    edit(&mut spec, |spec| {
        rename_property(spec, &at("/components/schemas/Cat/properties/name"), "title")
    })
    .unwrap();
    assert!(
        spec.text().contains("#/components/schemas/Cat/properties/title"),
        "{}",
        spec.text()
    );
}
