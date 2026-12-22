use serde_json::json;

use super::*;

#[test]
fn accepts_and_rejects_each_text_format() {
    let cases = [
        ("date-time", "2027-01-09T14:00:00Z", "2027-01-09T14:00:00"),
        ("date-time", "2027-01-09t14:00:00.5+02:00", "2027-01-09 14:00:00Z"),
        ("date", "2028-02-29", "2027-02-29"),
        ("time", "23:59:60", "24:00:00"),
        ("email", "cat@example.com", "cat example.com"),
        ("uuid", "7d1f0c52-1a7e-4c3b-9f0e-2b6d8a4c1e90", "7d1f0c52"),
        ("uri", "https://example.com/a", "/relative"),
        ("ipv4", "192.0.2.1", "256.0.0.1"),
        ("ipv6", "2001:db8::1", "2001:db8"),
        ("byte", "aGVsbG8=", "not base64!"),
    ];
    for (format, good, bad) in cases {
        assert!(text_matches(format, good), "{format} {good}");
        assert!(!text_matches(format, bad), "{format} {bad}");
    }
}

#[test]
fn odd_input_does_not_panic() {
    for text in ["", "é:é:é", "+", "T", "1-2-é", "12:00:00+é"] {
        for format in ["date-time", "date", "time"] {
            assert!(!text_matches(format, text));
        }
    }
    assert!(text_matches("made-up", "anything"));
}

#[test]
fn integer_formats_have_limits() {
    let number = |value: serde_json::Value| value.as_number().unwrap().clone();
    assert!(number_matches("int32", &number(json!(2147483647))));
    assert!(!number_matches("int32", &number(json!(2147483648_u64))));
    assert!(!number_matches("int64", &number(json!(u64::MAX))));
}
