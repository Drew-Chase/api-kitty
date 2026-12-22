use super::{body_header, sent_names};
use crate::request::{FieldDraft, RequestDraft};

#[test]
fn only_a_body_that_is_sent_adds_a_content_type() {
    let mut draft = RequestDraft::default();
    assert_eq!(body_header(&draft), None);
    draft.body.content_type = Some("application/json".to_owned());
    assert_eq!(body_header(&draft), None);
    draft.body.text = "{}".to_owned();
    assert_eq!(body_header(&draft).unwrap().value, "application/json");
}

#[test]
fn unnamed_and_switched_off_headers_are_not_counted() {
    let off = FieldDraft {
        enabled: false,
        ..FieldDraft::new("X-Off", "1")
    };
    let draft = RequestDraft {
        headers: vec![FieldDraft::new("X-On", "1"), FieldDraft::new("", "1"), off],
        ..RequestDraft::default()
    };
    assert_eq!(sent_names(&draft).collect::<Vec<_>>(), ["X-On"]);
}
