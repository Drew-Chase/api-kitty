use serde_json::{Value, json};

use crate::{Document, Format, OpenApiVersion, SpecError, parse_value, whisker_cafe::at};

fn yaml(text: &str) -> Document {
    Document::parse(text, Format::Yaml).unwrap()
}

#[test]
fn a_new_spec_has_no_problems_and_no_history() {
    for format in [Format::Yaml, Format::Json] {
        let mut document = Document::new_spec("Cat: the café", format);
        assert_eq!(document.problems(), []);
        assert_eq!(document.get(&at("/info/title")), Some(&json!("Cat: the café")));
        assert_eq!(document.version(), Some(OpenApiVersion::V3_1));
        assert!(!document.is_dirty());
        assert!(!document.undo());
    }
    assert_eq!(
        Document::new_spec("Cafe", Format::Yaml).text(),
        "openapi: 3.1.0\ninfo:\n  title: Cafe\n  version: 0.1.0\npaths: {}\n"
    );
}

#[test]
fn an_imported_spec_starts_unsaved_and_cannot_be_undone_to_nothing() {
    let content = json!({ "openapi": "3.1.0", "info": { "title": "Cafe", "version": "1" }, "paths": {} });
    for format in [Format::Yaml, Format::Json] {
        let mut document = Document::imported(content.clone(), format).unwrap();
        assert_eq!(document.value(), &content);
        assert!(document.is_dirty());
        assert!(document.path().is_none());
        assert!(!document.undo());
    }
}

#[test]
fn imported_text_is_kept_as_written_and_starts_unsaved() {
    let text = "# our cafe\nopenapi: 3.0.3\n";
    let document = Document::imported_text(text, Format::Yaml).unwrap();
    assert_eq!(document.text(), text);
    assert!(document.is_dirty());
    assert!(!document.can_undo());
}

#[test]
fn values_can_be_read_without_being_a_spec() {
    let read = |text| parse_value(text, Format::Yaml);
    assert_eq!(
        read("swagger: 1\nb: [x]\n").unwrap(),
        json!({ "swagger": 1, "b": ["x"] })
    );
    assert!(matches!(read("a: 1\nb: [\n"), Err(SpecError::Syntax { line, .. }) if line >= 2));
}

#[test]
fn versions_are_recognised() {
    let version = |text| yaml(text).version();
    assert_eq!(version("openapi: 3.0.4"), Some(OpenApiVersion::V3_0));
    assert_eq!(version("openapi: 3.1"), Some(OpenApiVersion::V3_1));
    assert_eq!(version("openapi: 4.0.0"), None);
    assert_eq!(version(""), None);
}

#[test]
fn swagger_files_are_refused() {
    let refused = Document::parse("swagger: '2.0'\n", Format::Yaml);
    assert!(matches!(refused, Err(SpecError::Swagger2)));
}

#[test]
fn a_syntax_error_keeps_the_last_good_value() {
    let mut document = yaml("a: 1\n");
    document.set_text("a: 1\nb: [\n");
    let problem = document.syntax_error().unwrap().clone();
    assert!(problem.line >= 2);
    assert_eq!(document.problems(), [problem]);
    assert_eq!(document.value(), &json!({ "a": 1 }));
    assert_eq!(document.text(), "a: 1\nb: [\n");
    assert!(matches!(
        document.set(&at("/a"), json!(2)),
        Err(SpecError::Syntax { .. })
    ));
    assert!(matches!(document.remove(&at("/a")), Err(SpecError::Syntax { .. })));
    assert!(document.undo());
    assert!(document.syntax_error().is_none());
    document.set(&at("/a"), json!(2)).unwrap();
}

#[test]
fn a_malformed_file_can_still_be_shown() {
    let document = yaml("a: [\n");
    assert!(document.syntax_error().is_some());
    assert_eq!(document.value(), &Value::Null);
}

#[test]
fn json_errors_name_the_line() {
    let document = Document::parse("{\n  \"a\": 1,\n  \"b\": oops\n}", Format::Json).unwrap();
    assert_eq!(document.syntax_error().unwrap().line, 3);
}

#[test]
fn an_edit_that_changes_nothing_is_not_recorded() {
    let mut document = yaml("a: 1\n");
    document.set(&at("/a"), json!(1)).unwrap();
    document.set_text("a: 1\n");
    document.rename(&at("/a"), "a").unwrap();
    assert!(!document.undo());
}

#[test]
fn undoing_back_to_the_saved_text_is_not_dirty() {
    let mut document = yaml("a: 1\n");
    document.set(&at("/a"), json!(2)).unwrap();
    assert!(document.is_dirty());
    document.undo();
    assert!(!document.is_dirty());
}

#[test]
fn lines_and_pointers_match() {
    let document = yaml("# top\na:\n  - b: 1\n    c: 2\n\n  - d\ne: |\n  one\n  two\n");
    for (pointer, line) in [
        ("/a", 2),
        ("/a/0", 3),
        ("/a/0/b", 3),
        ("/a/0/c", 4),
        ("/a/1", 6),
        ("/e", 7),
    ] {
        assert_eq!(document.line_of(&at(pointer)), Some(line), "{pointer}");
    }
    for (line, pointer) in [
        (1, ""),
        (2, "/a"),
        (3, "/a/0/b"),
        (4, "/a/0/c"),
        (5, "/a"),
        (6, "/a/1"),
        (9, "/e"),
    ] {
        assert_eq!(document.pointer_at_line(line), Some(at(pointer)), "{line}");
    }
    assert_eq!(document.pointer_at_line(0), None);
    assert_eq!(document.pointer_at_line(10), None);
    assert_eq!(document.line_of(&at("/missing")), None);
}

#[test]
fn several_edits_can_be_one_undo_step() {
    let mut document = Document::new_spec("Cafe", Format::Yaml);
    let start = document.text().to_owned();
    let edited: Result<(), SpecError> = document.as_one_step(|document| {
        document.set(&at("/info/title"), json!("Bakery"))?;
        document.set(&at("/info/version"), json!("2.0.0"))
    });
    edited.unwrap();
    assert!(document.can_undo() && !document.can_redo());
    assert!(document.undo());
    assert_eq!(document.text(), start);
    assert!(!document.can_undo() && document.can_redo());
}

#[test]
fn a_step_that_fails_changes_nothing() {
    let mut document = Document::new_spec("Cafe", Format::Yaml);
    let start = document.text().to_owned();
    let edited = document.as_one_step(|document| {
        document.set(&at("/info/title"), json!("Bakery"))?;
        document.remove(&at("/nowhere"))
    });
    assert!(matches!(edited, Err(SpecError::NotFound(_))));
    assert_eq!(document.text(), start);
    assert!(!document.can_undo());
}
