use kitten_spec::Method;

use super::{Place, Usage};
use crate::state::OperationKey;
use crate::support::at;

fn read(pointer: &str) -> (Place, String) {
    let usage = Usage::at(at(pointer));
    (usage.place, usage.detail)
}

#[test]
fn operations_say_which_part_uses_the_schema() {
    let visits = Place::Operation(OperationKey::new(Method::Get, "/visits"));
    let cases = [
        ("responses/200/content/application~1json/schema/items", "200 response"),
        (
            "responses/default/headers/X-Cat/schema",
            "default response, X-Cat header",
        ),
        ("requestBody/content/a/schema", "request body"),
        ("parameters/0/schema", "parameter"),
    ];
    for (inside, detail) in cases {
        let found = read(&format!("/paths/~1visits/get/{inside}"));
        assert_eq!(found, (visits.clone(), detail.to_owned()));
    }
}

#[test]
fn other_places_are_named_too() {
    let cases = [
        (
            "/components/schemas/Visit/properties/cat",
            Place::Schema("Visit".into()),
            "cat property",
        ),
        (
            "/components/schemas/Visit/properties/a/items/properties/properties",
            Place::Schema("Visit".into()),
            "a.properties property",
        ),
        (
            "/components/schemas/Visit/allOf/0",
            Place::Schema("Visit".into()),
            "schema",
        ),
        (
            "/components/responses/Missing/content/a/schema",
            Place::Elsewhere("Missing".into()),
            "shared response",
        ),
        (
            "/paths/~1cats/parameters/0/schema",
            Place::Elsewhere("/cats".into()),
            "every method",
        ),
        ("", Place::Elsewhere("The spec".into()), ""),
    ];
    for (pointer, place, detail) in cases {
        assert_eq!(read(pointer), (place, detail.to_owned()), "{pointer}");
    }
}
