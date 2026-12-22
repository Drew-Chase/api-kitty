use serde_json::json;

use super::{FieldKind, FieldSpec, Write, build};
use crate::screens::source_view::form::entries::Tag;
use crate::screens::source_view::subject::subject_of;
use crate::support::{SPEC, at, spec};

fn field(value: &str, present: bool, keeps_empty: bool) -> FieldSpec {
    FieldSpec {
        label: "Summary",
        pointer: at("/info/title"),
        kind: FieldKind::Line,
        value: value.to_owned(),
        present,
        keeps_empty,
    }
}

#[test]
fn only_a_change_is_written() {
    assert_eq!(field("a", true, false).write_for("a"), None);
    assert_eq!(field("", false, false).write_for(""), None);
    assert_eq!(field("a", true, false).write_for("b"), Some(Write::Set(json!("b"))));
    assert_eq!(field("a", true, false).write_for(""), Some(Write::Remove));
    assert_eq!(field("a", true, true).write_for(""), Some(Write::Set(json!(""))));
}

#[test]
fn an_operation_shows_its_fields_and_what_it_uses() {
    let spec = spec(SPEC);
    let pointer = at("/paths/~1visits/post");
    let form = build(&spec, &subject_of(spec.value(), &pointer)).unwrap();
    assert_eq!(form.title, "/visits");
    let values: Vec<_> = form
        .fields
        .iter()
        .map(|field| (field.label, field.value.as_str()))
        .collect();
    assert_eq!(values, [("Summary", "Book a visit"), ("Operation ID", "")]);
    let titles: Vec<_> = form.groups.iter().map(|group| group.title).collect();
    assert_eq!(titles, ["Request body", "Responses", "Security"]);
    let cat = at("/components/schemas/Cat");
    let expected = Tag::Schema {
        name: "Cat".to_owned(),
        target: cat,
    };
    assert_eq!(form.groups[0].entries[0].tags, [expected]);
}

#[test]
fn a_reference_to_nothing_is_marked() {
    let spec = spec(&SPEC.replace("schemas/Cat' }\n      responses", "schemas/Dog' }\n      responses"));
    let form = build(&spec, &subject_of(spec.value(), &at("/paths/~1visits/post"))).unwrap();
    assert_eq!(form.groups[0].entries[0].tags, [Tag::Missing("Dog".to_owned())]);
}

#[test]
fn a_shared_parameter_is_edited_where_it_is_defined() {
    let spec = spec(
        "openapi: 3.0.3\ninfo: { title: a, version: '1' }\npaths:\n  /a:\n    get:\n      parameters:\n        - $ref: '#/components/parameters/Id'\n      responses: {}\ncomponents:\n  parameters:\n    Id: { name: id, in: query }\n",
    );
    let pointer = at("/paths/~1a/get/parameters/0");
    let form = build(&spec, &subject_of(spec.value(), &pointer)).unwrap();
    assert!(form.is_shared);
    assert_eq!(form.fields[0].pointer, at("/components/parameters/Id/name"));
}

#[test]
fn text_with_line_breaks_gets_a_box_that_keeps_them() {
    let spec = spec("openapi: 3.0.3\ninfo: { title: \"a\\nb\", version: 1 }\npaths: {}\n");
    let form = build(&spec, &subject_of(spec.value(), &at("/info"))).unwrap();
    let kinds: Vec<_> = form.fields.iter().map(|field| (field.label, field.kind)).collect();
    assert_eq!(
        kinds,
        [("Title", FieldKind::Paragraph), ("Description", FieldKind::Paragraph)]
    );
}
