use serde_json::json;

use super::{Kind, subject_of};
use crate::support::at;

fn kind_at(pointer: &str) -> (Kind, String) {
    let root = json!({
        "paths": { "/visits": { "post": { "responses": {
            "409": { "content": { "application/json": { "schema": { "$ref": "#/components/schemas/A" } } } },
        } } } },
    });
    let subject = subject_of(&root, &at(pointer));
    (subject.kind, subject.pointer.to_string())
}

#[test]
fn the_closest_thing_around_the_cursor_is_chosen() {
    let post = "/paths/~1visits/post";
    assert_eq!(kind_at(&format!("{post}/summary")), (Kind::Operation, post.to_owned()));
    assert_eq!(
        kind_at(&format!("{post}/responses")),
        (Kind::Operation, post.to_owned())
    );
    let parameter = format!("{post}/parameters/0");
    assert_eq!(
        kind_at(&format!("{parameter}/name")),
        (Kind::Parameter, parameter.clone())
    );
    assert_eq!(
        kind_at("/paths/~1visits"),
        (Kind::PathItem, "/paths/~1visits".to_owned())
    );
    assert_eq!(kind_at("/servers/0/url"), (Kind::Server, "/servers/0".to_owned()));
    let property = "/components/schemas/Cat/properties/name";
    assert_eq!(kind_at(property), (Kind::Schema, property.to_owned()));
}

#[test]
fn a_reference_shows_what_holds_it() {
    let response = "/paths/~1visits/post/responses/409";
    let link = format!("{response}/content/application~1json/schema/$ref");
    assert_eq!(kind_at(&link), (Kind::Response, response.to_owned()));
}

#[test]
fn anywhere_else_shows_the_api_details() {
    assert_eq!(kind_at("/openapi"), (Kind::Info, "/info".to_owned()));
    assert_eq!(kind_at(""), (Kind::Info, "/info".to_owned()));
}
