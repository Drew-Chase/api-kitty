use kitten_spec::Method;

use super::{add, is_status, remove, set_status};
use crate::screens::endpoint_editor::edits::Outcome;
use crate::state::OperationKey;
use crate::support::{at, spec};

const SPEC: &str = "\
openapi: 3.0.3
paths:
  /cats:
    get:
      responses:
        '200': # fine
          description: OK
          x-cache:   1
        '404': { $ref: '#/components/responses/Missing' }
components:
  responses:
    Missing: { description: Not here }
";

fn key() -> OperationKey {
    OperationKey::new(Method::Get, "/cats")
}

#[test]
fn a_new_response_is_added_at_the_end() {
    let mut spec = spec(SPEC);
    assert_eq!(add(&mut spec, &key(), "500", "Broken").unwrap(), Outcome::Done);
    let added = spec.get(&at("/paths/~1cats/get/responses/500/description"));
    assert_eq!(added.and_then(|text| text.as_str()), Some("Broken"));
    assert!(SPEC.lines().all(|line| spec.text().lines().any(|now| now == line)));
}

#[test]
fn a_status_must_be_valid_and_new() {
    assert!(["200", "4XX", "default", "599"].into_iter().all(is_status));
    assert!(
        ["", "20", "600", "4xx", "2000", "ok", "４XX"]
            .into_iter()
            .all(|status| !is_status(status))
    );
    let mut spec = spec(SPEC);
    assert!(matches!(
        add(&mut spec, &key(), "200", "Again").unwrap(),
        Outcome::Refused(_)
    ));
    assert!(matches!(
        set_status(&mut spec, &key(), "200", "404").unwrap(),
        Outcome::Refused(_)
    ));
    assert_eq!(spec.text(), SPEC);
}

#[test]
fn changing_a_status_keeps_its_contents_and_comments() {
    let mut spec = spec(SPEC);
    set_status(&mut spec, &key(), "200", "201").unwrap();
    assert_eq!(spec.text(), SPEC.replace("'200'", "'201'"));
}

#[test]
fn removing_a_shared_response_keeps_the_component() {
    let mut spec = spec(SPEC);
    remove(&mut spec, &key(), "404").unwrap();
    let line = "        '404': { $ref: '#/components/responses/Missing' }\n";
    assert_eq!(spec.text(), SPEC.replace(line, ""));
}

#[test]
fn the_last_response_stays_in_3_0_and_goes_in_3_1() {
    let mut older = spec(SPEC);
    remove(&mut older, &key(), "404").unwrap();
    assert!(matches!(
        remove(&mut older, &key(), "200").unwrap(),
        Outcome::Refused(_)
    ));
    let mut newer = spec(&SPEC.replace("3.0.3", "3.1.0"));
    remove(&mut newer, &key(), "404").unwrap();
    remove(&mut newer, &key(), "200").unwrap();
    assert_eq!(newer.get(&at("/paths/~1cats/get/responses")), None);
}
