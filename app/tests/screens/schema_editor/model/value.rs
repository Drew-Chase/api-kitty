use serde_json::json;

use super::{Entry, text_of};

#[test]
fn text_becomes_the_value_the_type_needs() {
    assert_eq!(Entry::Text.read(" 12 "), Ok(json!(" 12 ")));
    assert_eq!(Entry::Count.read(" 12 "), Ok(json!(12)));
    assert_eq!(Entry::Integer.read("-3"), Ok(json!(-3)));
    assert_eq!(Entry::Number.read("0.1"), Ok(json!(0.1)));
    assert_eq!(Entry::Boolean.read("true"), Ok(json!(true)));
}

#[test]
fn other_text_is_refused() {
    assert!(Entry::Count.read("-1").is_err());
    assert!(Entry::Integer.read("1.5").is_err());
    assert!(Entry::Number.read("many").is_err());
    assert!(Entry::Boolean.read("yes").is_err());
}

#[test]
fn numbers_are_shown_as_they_are_read_back() {
    for value in [json!(1.5), json!(-4), json!(u64::MAX)] {
        assert_eq!(Entry::Number.read(&text_of(&value)), Ok(value));
    }
}
