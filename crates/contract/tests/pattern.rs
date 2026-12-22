use super::*;

fn matches(pattern: &str, text: &str) -> bool {
    compile(pattern).unwrap().is_match(text)
}

#[test]
fn shorthand_classes_are_ascii() {
    assert!(matches(r"^\d+$", "42"));
    assert!(!matches(r"^\d+$", "٤٢"));
    assert!(!matches(r"^\w+$", "é"));
    assert!(matches(r"^[\w.-]+$", "a_b.c-d"));
    assert!(matches(r"^[^\d]+$", "abc"));
}

#[test]
fn class_characters_stay_literal() {
    assert!(matches(r"^[[&~]+$", "[&~"));
    assert!(matches(r"^[a&&b]+$", "a&b"));
    assert!(matches(r"^\/visits\/\d$", "/visits/1"));
}

#[test]
fn unsupported_patterns_do_not_compile() {
    assert!(compile(r"^(?=a)a$").is_none());
    assert!(compile(r"(a)\1").is_none());
    assert!(compile(&"a".repeat(3_000)).is_none());
    assert!(compile(r"a{1000}{1000}{1000}").is_none());
}
