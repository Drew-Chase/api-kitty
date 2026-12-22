use super::{encode, link_to, linked_schema, short_name};

#[test]
fn names_survive_being_written_as_links() {
    for name in ["Cat", "cat.v2", "a/b~c", "with space", "50%", "a+b&c=d", "Kočka"] {
        assert_eq!(linked_schema(&link_to(name)).as_deref(), Some(name), "{name}");
    }
}

#[test]
fn only_whole_shared_schemas_are_linked_schemas() {
    assert_eq!(linked_schema("#/components/schemas/Cat/properties/id"), None);
    assert_eq!(linked_schema("cats.yaml#/components/schemas/Cat"), None);
    assert_eq!(linked_schema("#/components/responses/Cat"), None);
}

#[test]
fn other_links_are_named_by_their_end() {
    assert_eq!(short_name("#/components/schemas/Cat/properties/id"), "id");
    assert_eq!(short_name("cats.yaml"), "cats.yaml");
    assert_eq!(short_name("cats/"), "cats/");
    assert_eq!(encode(&["paths", "/cats/{id}"]), "#/paths/~1cats~1%7Bid%7D");
}
