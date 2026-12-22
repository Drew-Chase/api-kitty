use serde_json::{Value, json};

use super::*;

fn chosen(content: Value, content_type: Option<&str>) -> Option<Value> {
    find(content.as_object().unwrap(), content_type).cloned()
}

#[test]
fn picks_the_most_precise_match() {
    let content = json!({"*/*": 1, "text/*": 2, "text/plain": 3, "text/plain; charset=utf-8": 4});
    let pick = |kind| chosen(content.clone(), Some(kind));
    assert_eq!(pick("text/plain; charset=UTF-8"), Some(json!(4)));
    assert_eq!(pick("Text/Plain"), Some(json!(3)));
    assert_eq!(pick("text/html"), Some(json!(2)));
    assert_eq!(pick("image/png"), Some(json!(1)));
    assert_eq!(chosen(content.clone(), None), Some(json!(1)));
}

#[test]
fn says_what_was_expected() {
    let content = json!({"application/json": {}});
    let failed = check(content.as_object().unwrap(), false, Some("text/html"));
    assert_eq!(failed.details, ["Expected application/json, but got text/html"]);
}

#[test]
fn recognises_json_suffixes() {
    assert!(is_json("application/problem+json"));
    assert!(!is_json("text/plain"));
    assert!(!is_json("nonsense"));
}
