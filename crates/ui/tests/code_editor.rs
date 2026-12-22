use super::{CodeLanguage, line_height};

#[test]
fn the_language_follows_the_content_type() {
    assert_eq!(
        CodeLanguage::for_content_type("application/json; charset=utf-8"),
        CodeLanguage::Json
    );
    assert_eq!(
        CodeLanguage::for_content_type("application/problem+JSON"),
        CodeLanguage::Json
    );
    assert_eq!(CodeLanguage::for_content_type("application/yaml"), CodeLanguage::Yaml);
    assert_eq!(CodeLanguage::for_content_type("text/html"), CodeLanguage::Plain);
}

#[test]
fn lines_are_20_high_at_the_default_size() {
    assert_eq!(line_height(13.), 20.);
    assert!(line_height(16.) > 20.);
}
