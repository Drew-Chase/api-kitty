use kitten_spec::Method;

use super::{COMMON_TYPES, content_types};
use crate::request::BodyDraft;
use crate::support::{SPEC, operation, spec};

#[test]
fn described_types_come_first_and_the_current_one_is_kept() {
    let spec = spec(SPEC);
    let body = BodyDraft {
        content_type: Some("text/csv".to_owned()),
        ..BodyDraft::default()
    };
    let book = operation(&spec, Method::Post, "/visits");
    assert_eq!(content_types(&book, &body), ["application/json", "text/csv"]);
    let get = operation(&spec, Method::Get, "/cats/{catId}");
    assert_eq!(content_types(&get, &BodyDraft::default()), COMMON_TYPES);
}
