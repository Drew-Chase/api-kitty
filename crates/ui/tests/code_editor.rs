use super::{CodeLanguage, Mark, line_height, marks};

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

#[test]
fn a_problem_stays_visible_on_the_current_line() {
    assert_eq!(marks(&[3, 7], Some(3)), [(3, Mark::Problem), (7, Mark::Problem)]);
    assert_eq!(marks(&[3], Some(5)), [(3, Mark::Problem), (5, Mark::Current)]);
    assert!(marks(&[0], None).is_empty());
}
