use kitten_spec::Format;

use super::suggested_file_name;

#[test]
fn suggests_a_file_name_from_the_title() {
    assert_eq!(suggested_file_name("Whisker Cafe!", Format::Yaml), "whisker-cafe.yaml");
    assert_eq!(suggested_file_name("../..", Format::Json), "openapi.json");
}
