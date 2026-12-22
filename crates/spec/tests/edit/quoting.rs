use super::{double_quoted, is_safe_plain, literal_header};

#[test]
fn text_that_yaml_would_misread_is_quoted() {
    for text in [
        "",
        "true",
        "Null",
        "12",
        "1.5",
        "no",
        "On",
        "12:30",
        "2026-01-01",
        "a: b",
        "a #b",
        "- a",
        "*a",
        " a",
        "a:",
    ] {
        assert!(!is_safe_plain(text, false), "{text}");
    }
    for text in ["a", "3.1.0", "it's", "a:b", "/cats/{id}", "a, b", "http://x/y#z", "x-1"] {
        assert!(is_safe_plain(text, false), "{text}");
    }
    assert!(!is_safe_plain("/cats/{id}", true));
}

#[test]
fn hidden_characters_are_escaped() {
    assert_eq!(double_quoted("a\u{85}\u{feff}\n\"é"), r#""a\u0085\ufeff\n\"é""#);
}

#[test]
fn only_readable_text_becomes_a_literal_block() {
    assert_eq!(literal_header("a\nb"), Some("|-"));
    assert_eq!(literal_header("a\n\nb\n"), Some("|"));
    for text in ["a", " a\nb", "a\n\n", "a\n  \nb", "a\tb\nc", "\na"] {
        assert_eq!(literal_header(text), None, "{text:?}");
    }
}
