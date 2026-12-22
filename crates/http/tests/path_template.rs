use super::*;

fn values(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

#[test]
fn values_are_percent_encoded() {
    let filled = fill_path("/users/{id}/{file}.json", &values(&[("id", "a/b ?"), ("file", "é")]));

    assert_eq!(filled.unwrap(), "/users/a%2Fb%20%3F/%C3%A9.json");
}

#[test]
fn every_missing_value_is_reported_once() {
    let error = fill_path("/{a}/{b}/{a}", &values(&[("b", "")])).unwrap_err();

    assert_eq!(error, HttpError::MissingPathValues(vec!["a".into(), "b".into()]));
}

#[test]
fn stray_braces_stay() {
    let filled = fill_path("/x}/{y/{z}", &values(&[("z", "1")]));

    assert_eq!(filled.unwrap(), "/x}/{y/1");
}

#[test]
fn dot_segments_cannot_climb_the_path() {
    assert!(fill_path("/a/{id}", &values(&[("id", "..")])).is_err());
}
