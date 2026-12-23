use std::path::Path;

use kitten_spec::Format;

use super::{fits_format, suggested_file_name};

#[test]
fn suggests_a_file_name_from_the_title() {
    assert_eq!(suggested_file_name("Whisker Cafe!", Format::Yaml), "whisker-cafe.yaml");
    assert_eq!(suggested_file_name("../..", Format::Json), "openapi.json");
}

#[test]
fn suggested_names_are_short_and_not_reserved() {
    assert_eq!(suggested_file_name("NUL", Format::Yaml), "nul-api.yaml");
    assert_eq!(suggested_file_name("com1", Format::Yaml), "com1-api.yaml");
    assert_eq!(suggested_file_name("Company", Format::Yaml), "company.yaml");
    assert_eq!(suggested_file_name(&"é".repeat(300), Format::Json).chars().count(), 85);
}

#[test]
fn a_file_must_not_have_the_other_formats_extension() {
    assert!(fits_format(Path::new("a.yml"), Format::Yaml));
    assert!(fits_format(Path::new("a"), Format::Yaml));
    assert!(!fits_format(Path::new("a.JSON"), Format::Yaml));
    assert!(!fits_format(Path::new("a.yaml"), Format::Json));
}
