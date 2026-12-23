use std::collections::HashSet;

use serde_json::json;

use super::*;
use crate::collection::Variable;

#[test]
fn variables_and_comments_are_read_as_json() {
    let secret = HashSet::from(["key".to_owned()]);
    let variables = [
        Variable::new("n", "5"),
        Variable::new("text", "say \"hi\""),
        Variable::new("key", "x"),
    ];
    let scope = Scope::new(&secret).with(&variables);
    let text = r#"{ // note
        "n": {{n}}, "t": {{text}}, "in": "a {{text}} // b", "k": "{{key}}", "k2": {{key}},
        "m": "{{gone}}", "m2": {{gone}}, /* more */ "esc": "\\\"{{n}}é"
    }"#;
    assert_eq!(
        read(text, &scope).unwrap(),
        json!({
            "n": 5, "t": "say \"hi\"", "in": "a say \"hi\" // b", "k": "", "k2": "",
            "m": "<gone>", "m2": null, "esc": "\\\"5é"
        })
    );
}

#[test]
fn text_that_is_not_json_is_refused() {
    let none = HashSet::new();
    for text in ["", "{", "/*", "//", "\"\\", "{{", "é"] {
        assert_eq!(read(text, &Scope::new(&none)), None, "{text}");
    }
}

#[test]
fn a_trailing_comma_is_accepted_outside_strings() {
    let none = HashSet::new();
    let text = "{\"a\": [1, 2,\n ], \"b\": \",]\", }";
    assert_eq!(read(text, &Scope::new(&none)), Some(json!({ "a": [1, 2], "b": ",]" })));
}
