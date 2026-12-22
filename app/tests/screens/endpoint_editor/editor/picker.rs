use super::matching;
use crate::screens::endpoint_editor::schema::SchemaChoice;

#[test]
fn schemas_are_found_by_part_of_their_name() {
    let choices = [
        SchemaChoice::Type("string"),
        SchemaChoice::Named("Cat".into()),
        SchemaChoice::Named("CatInput".into()),
    ];
    assert_eq!(*matching(&choices, " cat "), [1, 2]);
    assert_eq!(*matching(&choices, ""), [0, 1, 2]);
    assert!(matching(&choices, "dog").is_empty());
}
