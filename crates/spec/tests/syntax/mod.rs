use serde_json::json;

use super::{Format, parse};

#[test]
fn json_values_are_read_exactly() {
    let text = "\u{feff}{\"a\\/b\": \"\\ud83d\\udc08\", \"n\": [1.0, -5, 18446744073709551615, 1e2, null, true]}";
    let parsed = parse(text, Format::Json).unwrap();
    assert_eq!(
        parsed.value,
        json!({ "a/b": "🐈", "n": [1.0, -5, u64::MAX, 100.0, null, true] })
    );
}

#[test]
fn json_mistakes_are_reported() {
    for text in [
        "{",
        "{a: 1}",
        "[1,]",
        "{\"a\": 1} 2",
        "[1e999]",
        "[\"\\ud800\"]",
        "{\"a\": 1, \"a\": 2}",
        "// no",
    ] {
        assert!(parse(text, Format::Json).is_err(), "{text}");
    }
}

#[test]
fn blank_files_hold_nothing() {
    for format in [Format::Yaml, Format::Json] {
        assert!(parse(" \n\n", format).unwrap().value.is_null());
    }
}
