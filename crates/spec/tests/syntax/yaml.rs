use serde_json::{Value, json};

use crate::{
    Format,
    syntax::{Node, parse},
};

fn value(text: &str) -> Value {
    parse(text, Format::Yaml).unwrap().value
}

#[test]
fn keys_are_always_text() {
    assert_eq!(
        value("200: a\n'201': b\ntrue: c\n? d\n: e\n"),
        json!({ "200": "a", "201": "b", "true": "c", "d": "e" })
    );
}

#[test]
fn aliases_and_merges_are_expanded() {
    let text = "base: &base { a: 1, b: 2 }\nsame: *base\nmore:\n  <<: *base\n  b: 3\n'<<': plain\n";
    let base = json!({ "a": 1, "b": 2 });
    assert_eq!(
        value(text),
        json!({ "base": base, "same": base, "more": { "b": 3, "a": 1 }, "<<": "plain" })
    );
}

#[test]
fn tags_can_force_text() {
    assert_eq!(
        value("a: !!str 12\nb: ! 12\nc: !!int 12\n"),
        json!({ "a": "12", "b": "12", "c": 12 })
    );
}

#[test]
fn ambiguous_files_are_refused() {
    for text in ["a: 1\na: 2\n", "a: 1\n---\nb: 2\n", "[a]: 1\n", "a: *missing\n"] {
        assert!(parse(text, Format::Yaml).is_err(), "{text}");
    }
}

#[test]
fn nodes_know_where_they_are_written() {
    let text = "é: \"ü\" # c\nlist:\n- [a, ] # d\n- 'it''s'\nend: {x: \"q\\\"\" }\r\n";
    let parsed = parse(text, Format::Yaml).unwrap();
    let written = |node: &Node| text[node.start..node.end].to_owned();
    let entries = &parsed.root.collection().unwrap().children;
    assert_eq!(written(&entries[0].node), "\"ü\"");
    let items = &entries[1].node.collection().unwrap().children;
    assert_eq!(written(&items[0].node), "[a, ]");
    assert_eq!(written(&items[1].node), "'it''s'");
    assert_eq!(&text[items[1].start..items[1].value_from], "-");
    let last = &entries[2].node.collection().unwrap().children[0];
    assert_eq!(written(&last.node), "\"q\\\"\"");
}
