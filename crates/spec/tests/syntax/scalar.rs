use serde_json::{Value, json};

use super::resolve_plain;

#[test]
fn plain_scalars_follow_the_core_schema() {
    let cases = [
        ("", Value::Null),
        ("~", Value::Null),
        ("True", json!(true)),
        ("yes", json!("yes")),
        ("012", json!(12)),
        ("+5", json!(5)),
        ("0x1F", json!(31)),
        ("0o17", json!(15)),
        ("0x", json!("0x")),
        ("1.", json!(1.0)),
        (".5", json!(0.5)),
        ("-1e3", json!(-1000.0)),
        ("1.2.3", json!("1.2.3")),
        ("-", json!("-")),
        ("2026-01-01", json!("2026-01-01")),
        (".inf", json!(".inf")),
        ("infinity", json!("infinity")),
        ("1_000", json!("1_000")),
    ];
    for (text, expected) in cases {
        assert_eq!(resolve_plain(text), expected, "{text}");
    }
}
