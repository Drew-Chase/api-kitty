use std::path::PathBuf;

use kitten_spec::ParameterLocation;

use super::{FieldId, PairList, Side};
use crate::request::{FieldDraft, FormFieldDraft, FormValue, ParameterDraft, RequestDraft};

fn draft() -> RequestDraft {
    let mut draft = RequestDraft {
        parameters: vec![ParameterDraft {
            name: "limit".to_owned(),
            location: ParameterLocation::Query,
            value: String::new(),
            enabled: false,
            sensitive: false,
        }],
        headers: vec![FieldDraft::new("X-One", "1")],
        ..RequestDraft::default()
    };
    draft.body.fields.push(FormFieldDraft {
        name: "photo".to_owned(),
        value: FormValue::File(PathBuf::new()),
        enabled: true,
    });
    draft
}

fn written(id: &FieldId, text: &str) -> RequestDraft {
    let mut draft = draft();
    id.write(&mut draft, text.to_owned());
    draft
}

#[test]
fn every_field_reads_back_what_was_written() {
    let fields = [
        FieldId::Parameter(ParameterLocation::Query, "limit".to_owned()),
        FieldId::Pair(PairList::Headers, 0, Side::Name),
        FieldId::Pair(PairList::Headers, 0, Side::Value),
        FieldId::Form(0, Side::Name),
        FieldId::Form(0, Side::Value),
        FieldId::BodyFile,
    ];
    for id in fields {
        assert_eq!(id.read(&written(&id, "typed")).as_deref(), Some("typed"), "{id:?}");
    }
}

#[test]
fn typing_a_value_switches_the_parameter_on() {
    let id = FieldId::Parameter(ParameterLocation::Query, "limit".to_owned());
    assert!(written(&id, "20").parameters[0].enabled);
    assert!(!written(&id, "").parameters[0].enabled);
}

#[test]
fn a_file_field_stays_a_file_field() {
    let draft = written(&FieldId::Form(0, Side::Value), "/tmp/mochi.png");
    assert!(draft.body.fields[0].value == FormValue::File(PathBuf::from("/tmp/mochi.png")));
}

#[test]
fn rows_that_are_gone_are_left_alone() {
    let id = FieldId::Pair(PairList::Query, 3, Side::Value);
    assert!(written(&id, "typed") == draft());
    assert_eq!(id.read(&draft()), None);
}
