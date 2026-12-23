use super::NAME_KEY;
use crate::{Document, Format};

const YAML: &str = "# our cafe\nopenapi: 3.0.3 # old\ninfo: { title: Cafe, version: 1.0.0 }\npaths: {}\n";

fn yaml(text: &str) -> Document {
    Document::parse(text, Format::Yaml).unwrap()
}

#[test]
fn a_name_is_added_changed_and_removed_without_touching_the_rest() {
    let mut document = yaml(YAML);
    assert_eq!(document.name(), None);
    document.set_name("  Whisker: Cafe ").unwrap();
    assert_eq!(document.name().as_deref(), Some("Whisker: Cafe"));
    assert!(document.text().starts_with(YAML));
    assert_eq!(yaml(document.text()).name(), document.name());
    assert_eq!(document.problems(), []);

    document.set_name("Other").unwrap();
    assert_eq!(document.text(), format!("{YAML}{NAME_KEY}: 'Other'\n"));
    document.set_name(" ").unwrap();
    assert_eq!(document.text(), YAML);
    document.set_name("").unwrap();
    assert_eq!(document.text(), YAML);
}

#[test]
fn a_json_spec_can_be_named() {
    let mut document = Document::new_spec("Cafe", Format::Json);
    document.set_name("Whiskers").unwrap();
    let reopened = Document::parse(document.text(), Format::Json).unwrap();
    assert_eq!(reopened.name().as_deref(), Some("Whiskers"));
}

#[test]
fn odd_names_are_ignored_or_put_on_one_line() {
    let name = |value: &str| yaml(&format!("openapi: 3.1.0\n{NAME_KEY}: {value}\n")).name();
    assert_eq!(name("7"), None);
    assert_eq!(name("' '"), None);
    assert_eq!(name("[a]"), None);
    assert_eq!(name("\"Two\\nlines\""), Some("Two lines".to_owned()));
}

#[test]
fn a_spec_with_a_syntax_error_cannot_be_named() {
    let mut document = yaml("openapi: 3.1.0\n");
    document.set_text("openapi: [\n");
    assert!(document.set_name("Cafe").is_err());
}
