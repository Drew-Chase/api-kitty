use kitten_spec::Method;

use super::{add, remove};
use crate::screens::endpoint_editor::edits::Outcome;
use crate::state::OperationKey;
use crate::support::spec;

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats:
    get:
      tags: [cats,  pets]  # both
      responses: {}
";

#[test]
fn tags_come_and_go_without_touching_the_rest() {
    let key = OperationKey::new(Method::Get, "/cats");
    let mut spec = spec(SPEC);
    assert_eq!(add(&mut spec, &key, "new").unwrap(), Outcome::Done);
    assert!(matches!(add(&mut spec, &key, "new").unwrap(), Outcome::Refused(_)));
    assert!(spec.text().contains("cats,  pets, new]  # both"));
    remove(&mut spec, &key, "new").unwrap();
    assert_eq!(spec.text(), SPEC);
    remove(&mut spec, &key, "cats").unwrap();
    remove(&mut spec, &key, "pets").unwrap();
    assert!(!spec.text().contains("tags"));
    assert_eq!(remove(&mut spec, &key, "pets").unwrap(), Outcome::Gone);
}
