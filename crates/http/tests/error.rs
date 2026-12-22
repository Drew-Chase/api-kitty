use super::*;

#[test]
fn missing_values_are_listed_together() {
    let error = HttpError::MissingPathValues(vec!["id".into(), "name".into()]);

    assert!(error.to_string().contains("id, name"));
}
