use super::*;
use crate::collection::Collection;

fn template(raw: &str) -> String {
    read(raw, &Secrets::gather(&Collection::default())).template
}

#[test]
fn every_kind_of_placeholder_becomes_a_parameter() {
    assert_eq!(template("/a/:id/{{ b }}/{c}/x{{d}}.json"), "/a/{id}/{b}/{c}/x{d}.json");
    assert_eq!(template("/a/:id/b/:id"), "/a/{id}/b/{id2}");
    assert_eq!(template(""), "/");
    assert_eq!(template("a"), "/a");
}

#[test]
fn other_characters_stay_literal() {
    assert_eq!(template("/a:b/{x/y}/c d"), "/a:b/%7Bx/y%7D/c%20d");
    assert_eq!(template("/:/a"), "/:/a");
}

#[test]
fn shapes_ignore_parameter_names() {
    assert_eq!(shape("/a/{id}/b"), shape("/a/{cat}/b"));
    assert_eq!(names("/a/{id}/{b}"), ["id", "b"]);
}
