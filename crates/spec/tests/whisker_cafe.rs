use serde_json::{Value, json};

use crate::{Document, Format, Pointer};

pub(crate) const YAML: &str = include_str!("fixtures/whisker-cafe.yaml");
pub(crate) const JSON: &str = include_str!("fixtures/whisker-cafe.json");

pub(crate) fn yaml() -> Document {
    Document::parse(YAML, Format::Yaml).unwrap()
}

pub(crate) fn json() -> Document {
    Document::parse(JSON, Format::Json).unwrap()
}

pub(crate) fn at(pointer: &str) -> Pointer {
    Pointer::parse(pointer).unwrap()
}

fn assert_only_change(before: &str, after: &str, removed: &str, added: &str) {
    assert!(before.contains(removed), "{removed:?} isn't in the original");
    let expected = before.replacen(removed, added, 1);
    assert_eq!(after, expected);
}

#[test]
fn both_formats_hold_the_same_spec() {
    assert_eq!(yaml().value(), json().value());
}

#[test]
fn the_fixtures_have_no_problems() {
    assert_eq!(yaml().problems(), []);
    assert_eq!(json().problems(), []);
}

#[test]
fn setting_a_scalar_keeps_its_comment() {
    let mut document = yaml();
    document
        .set(&at("/servers/0/url"), json!("http://localhost:5000"))
        .unwrap();
    assert_only_change(YAML, document.text(), "localhost:4000", "localhost:5000");
}

#[test]
fn setting_a_scalar_keeps_its_quotes() {
    let mut document = yaml();
    document.set(&at("/info/version"), json!("2.0.0")).unwrap();
    document
        .set(&at("/info/contact/email"), json!("hi@whisker.example"))
        .unwrap();
    let expected = YAML
        .replace("'1.4.0'", "'2.0.0'")
        .replace("\"desk@whisker.example\"", "\"hi@whisker.example\"");
    assert_eq!(document.text(), expected);
}

#[test]
fn adding_a_response_writes_a_quoted_status() {
    let mut document = yaml();
    let response = at("/paths/~1visits/post/responses/422");
    document
        .set(&response, json!({ "description": "Closed: come back later" }))
        .unwrap();
    assert_only_change(
        YAML,
        document.text(),
        "                $ref: '#/components/schemas/Problem'\n      security:\n",
        "                $ref: '#/components/schemas/Problem'\n        '422':\n          description: 'Closed: come back later'\n      security:\n",
    );
}

#[test]
fn removing_a_path_takes_its_comment_along() {
    let mut document = yaml();
    document.remove(&at("/paths/~1visits~1{visitId}")).unwrap();
    let start = YAML.find("  # Moving a visit").unwrap();
    let end = YAML.find("  /treats:").unwrap();
    let expected = format!("{}\n{}", &YAML[..start], &YAML[end..]);
    assert_eq!(document.text(), expected);
}

#[test]
fn setting_a_whole_schema_touches_only_what_differs() {
    let mut document = yaml();
    let schema = at("/components/schemas/Cat");
    let mut cat = document.get(&schema).unwrap().clone();
    cat["properties"]["id"]["readOnly"] = json!(false);
    cat["required"] = json!(["id", "name"]);
    cat["properties"]["age"] = json!({ "type": "integer" });
    document.set(&schema, cat).unwrap();
    let expected = YAML
        .replacen("[id, name, mood]", "[id, name]", 1)
        .replacen("readOnly: true", "readOnly: false", 1)
        .replacen(
            "            $ref: '#/components/schemas/Cat'\n    CatInput:",
            "            $ref: '#/components/schemas/Cat'\n        age:\n          type: integer\n    CatInput:",
            1,
        );
    assert_eq!(document.text(), expected);
}

#[test]
fn json_keeps_its_layout() {
    let mut document = json();
    document
        .set(&at("/paths/~1treats/get/summary"), json!("List \"treats\""))
        .unwrap();
    assert_only_change(JSON, document.text(), "\"List the treats\"", "\"List \\\"treats\\\"\"");

    let mut document = json();
    document.set(&at("/tags/-"), json!({ "name": "toys" })).unwrap();
    assert_only_change(
        JSON,
        document.text(),
        "      \"name\": \"treats\"\n    }\n  ],",
        "      \"name\": \"treats\"\n    },\n    {\n      \"name\": \"toys\"\n    }\n  ],",
    );
}

#[test]
fn windows_line_endings_survive_edits() {
    for (text, format) in [(YAML, Format::Yaml), (JSON, Format::Json)] {
        let mut unix = Document::parse(text, format).unwrap();
        let mut windows = Document::parse(text.replace('\n', "\r\n"), format).unwrap();
        assert_eq!(unix.value(), windows.value());
        for document in [&mut unix, &mut windows] {
            document.set(&at("/info/description"), json!("Two\nlines\n")).unwrap();
            let toy = json!({ "type": "object", "required": ["a"] });
            document.set(&at("/components/schemas/Toy"), toy).unwrap();
            document.remove(&at("/components/schemas/Treat")).unwrap();
            document.remove(&at("/servers/1")).unwrap();
        }
        assert_eq!(windows.text(), unix.text().replace('\n', "\r\n"));
    }
}

#[test]
fn every_value_can_be_set_to_something_else_and_back() {
    for (text, format) in [(YAML, Format::Yaml), (JSON, Format::Json)] {
        let original = Document::parse(text, format).unwrap();
        for pointer in all_pointers(original.value(), &Pointer::root()) {
            let mut document = original.clone();
            let old = document.get(&pointer).unwrap().clone();
            document.set(&pointer, json!("temporarily something else")).unwrap();
            assert!(document.undo());
            assert_eq!(document.text(), text);
            document.set(&pointer, json!(["a", { "b": 1 }])).unwrap();
            document.set(&pointer, old).unwrap();
            assert_eq!(document.value(), original.value(), "{pointer}");
        }
    }
}

#[test]
fn every_entry_can_be_removed() {
    for (text, format) in [(YAML, Format::Yaml), (JSON, Format::Json)] {
        let original = Document::parse(text, format).unwrap();
        for pointer in all_pointers(original.value(), &Pointer::root()) {
            let mut document = original.clone();
            document
                .remove(&pointer)
                .unwrap_or_else(|error| panic!("{pointer}: {error}"));
            assert!(document.undo());
            assert_eq!(document.text(), text);
        }
    }
}

#[test]
fn every_line_leads_to_a_pointer_on_that_line_or_above() {
    let document = yaml();
    for line in 3..=YAML.lines().count() {
        let pointer = document.pointer_at_line(line).unwrap();
        assert!(document.line_of(&pointer).unwrap() <= line, "{line} {pointer}");
    }
}

fn all_pointers(value: &Value, at: &Pointer) -> Vec<Pointer> {
    let children: Vec<_> = match value {
        Value::Object(entries) => entries.iter().map(|(key, value)| (at.child(key), value)).collect(),
        Value::Array(items) => {
            let indexed = items.iter().enumerate();
            indexed.map(|(index, value)| (at.child(index), value)).collect()
        }
        _ => Vec::new(),
    };
    children
        .into_iter()
        .flat_map(|(at, value)| std::iter::once(at.clone()).chain(all_pointers(value, &at)))
        .collect()
}

#[test]
fn setting_any_scalar_changes_only_its_own_lines() {
    for (text, format) in [(YAML, Format::Yaml), (JSON, Format::Json)] {
        let original = Document::parse(text, format).unwrap();
        for pointer in all_pointers(original.value(), &Pointer::root()) {
            let value = original.get(&pointer).unwrap();
            let is_short = !value.is_object() && !value.is_array() && !value.to_string().contains("\\n");
            if !is_short || pointer == at("/paths/~1treats/get/responses/200/description") {
                continue;
            }
            let mut document = original.clone();
            document.set(&pointer, json!("changed")).unwrap();
            let line = original.line_of(&pointer).unwrap();
            assert_eq!(
                without_line(document.text(), line),
                without_line(text, line),
                "{pointer}"
            );
        }
    }
}

fn without_line(text: &str, line: usize) -> Vec<&str> {
    let lines = text.split('\n').enumerate();
    lines
        .filter(|(index, _)| index + 1 != line)
        .map(|(_, text)| text)
        .collect()
}

fn with_a_comment_on_every_line() -> String {
    YAML.lines()
        .map(|line| {
            if line.is_empty() {
                "\n".to_owned()
            } else {
                format!("{line} # note\n")
            }
        })
        .collect()
}

#[test]
fn comments_beside_values_survive() {
    let text = with_a_comment_on_every_line();
    let original = Document::parse(text.as_str(), Format::Yaml).unwrap();
    for pointer in all_pointers(original.value(), &Pointer::root()) {
        let value = original.get(&pointer).unwrap();
        if value.is_object() || value.is_array() || value.to_string().contains("# note") {
            continue;
        }
        for replacement in [json!("changed"), json!({ "a": ["b"] }), json!("two\nlines")] {
            let mut document = original.clone();
            document.set(&pointer, replacement).unwrap();
            assert_eq!(
                document.text().matches("# note").count(),
                text.matches("# note").count(),
                "{pointer}"
            );
        }
    }
}

#[test]
fn additions_leave_every_existing_line_alone() {
    let text = with_a_comment_on_every_line();
    let original = Document::parse(text.as_str(), Format::Yaml).unwrap();
    for pointer in all_pointers(original.value(), &Pointer::root()) {
        let is_block = |line: usize| !text.lines().nth(line - 1).unwrap().contains(['{', '[']);
        let is_object = original.get(&pointer).unwrap().is_object();
        if !is_object || !is_block(original.line_of(&pointer).unwrap()) {
            continue;
        }
        let mut document = original.clone();
        document
            .set(&pointer.child("x-added"), json!(["b", { "c": 1 }]))
            .unwrap();
        let mut lines = document.text().lines();
        assert!(text.lines().all(|line| lines.any(|other| other == line)), "{pointer}");
    }
}
