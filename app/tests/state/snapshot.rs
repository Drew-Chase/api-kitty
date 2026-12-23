use kitten_spec::{Method, OpenApiVersion};

use super::OperationKey;
use crate::support::{SPEC, get_cat, snapshot};

#[test]
fn operation_keys_survive_being_written_down() {
    let key = get_cat();
    assert_eq!(key.to_string(), "GET /cats/{catId}");
    assert_eq!(key.to_string().parse(), Ok(key));
    assert!("FETCH /cats".parse::<OperationKey>().is_err());
}

#[test]
fn a_name_is_shown_instead_of_the_title() {
    assert_eq!(snapshot(SPEC).outline.label(), "Whiskers");
    let named = format!("{SPEC}x-apikitten-name: Cat API\n");
    assert_eq!(snapshot(&named).outline.label(), "Cat API");
}

#[test]
fn the_outline_describes_the_spec() {
    let outline = snapshot(SPEC).outline;
    assert_eq!(outline.title, "Whiskers");
    assert_eq!(
        (outline.version, outline.version_text.as_str()),
        (Some(OpenApiVersion::V3_0), "3.0.3")
    );
    assert_eq!(outline.operations.len(), 2);
    assert!(outline.schema("Cat").is_some());
    assert!(outline.operation(&OperationKey::new(Method::Put, "/visits")).is_none());
}
