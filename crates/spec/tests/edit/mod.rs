use serde_json::{Value, json};

use super::{Change, Draft, changes_to_set};
use crate::{
    Document, Format, Pointer, SpecError,
    random_edits::{COMPACT, Random, random_set},
    syntax,
    whisker_cafe::{JSON, YAML, at},
};

fn after(text: &str, edit: impl FnOnce(&mut Document) -> Result<(), SpecError>) -> String {
    let format = if text.starts_with('{') {
        Format::Json
    } else {
        Format::Yaml
    };
    let mut document = Document::parse(text, format).unwrap();
    edit(&mut document).unwrap();
    document.text().to_owned()
}

fn set(text: &str, pointer: &str, value: Value) -> String {
    after(text, |document| document.set(&at(pointer), value))
}

fn remove(text: &str, pointer: &str) -> String {
    after(text, |document| document.remove(&at(pointer)))
}

fn assert_refused(text: &str, edit: impl FnOnce(&mut Document) -> Result<(), SpecError>) -> SpecError {
    let mut document = Document::parse(text, Format::Yaml).unwrap();
    let error = edit(&mut document).unwrap_err();
    assert_eq!(document.text(), text);
    assert!(!document.undo());
    error
}

#[test]
fn a_scalar_becomes_an_object_and_back() {
    let object = "a: # why\n  b: 1\n  c:\n    - 2\nd: 3\n";
    assert_eq!(set("a: x # why\nd: 3\n", "/a", json!({ "b": 1, "c": [2] })), object);
    assert_eq!(set(object, "/a", json!("x")), "a: x # why\nd: 3\n");
}

#[test]
fn empty_documents_and_values_are_filled() {
    assert_eq!(set("", "/info/title", json!("A")), "info:\n  title: A\n");
    assert_eq!(set("# note", "/a", json!(1)), "# note\na: 1\n");
    assert_eq!(set("---\n", "/a", json!(1)), "---\na: 1\n");
    assert_eq!(set("a:\nb: 1\n", "/a/c", json!(2)), "a:\n  c: 2\nb: 1\n");
    assert_eq!(set("a: {}\n", "/a/c", json!(2)), "a:\n  c: 2\n");
    assert_eq!(set("a: [] # list\n", "/a/-", json!("x")), "a: # list\n  - x\n");
    assert_eq!(set("a: 1\n", "/tags/-", json!("x")), "a: 1\ntags:\n  - x\n");
}

#[test]
fn the_files_own_habits_are_followed() {
    let wide = "a:\n    b:\n    - 1\n";
    let expected = "a:\n    b:\n    - 1\n    c:\n        d:\n        - 2\n";
    assert_eq!(set(wide, "/a/c", json!({ "d": [2] })), expected);
    assert_eq!(set("a: \"x\"\n", "/b", json!("12")), "a: \"x\"\nb: \"12\"\n");
    assert_eq!(set("a: 1", "/b", json!(2)), "a: 1\nb: 2");
}

#[test]
fn flow_collections_stay_flow() {
    assert_eq!(set("t: [a, b] # c\n", "/t/-", json!("d, e")), "t: [a, b, 'd, e'] # c\n");
    assert_eq!(
        set("t: { a: 1 }\n", "/t/b", json!({ "c": [] })),
        "t: { a: 1, b: {c: []} }\n"
    );
    assert_eq!(remove("t: [a, b, c]\n", "/t/0"), "t: [b, c]\n");
    assert_eq!(remove("t: [a, b, c]\n", "/t/2"), "t: [a, b]\n");
    assert_eq!(remove("t: [a]\n", "/t/0"), "t: []\n");
    assert_eq!(
        set("t: [\n  a, # first\n  b\n]\n", "/t/-", json!("c")),
        "t: [\n  a, # first\n  b,\n  c\n]\n"
    );
}

#[test]
fn minified_and_indented_json_keep_their_spacing() {
    assert_eq!(set(r#"{"a":1}"#, "/b/c", json!([1, 2])), r#"{"a":1,"b":{"c":[1,2]}}"#);
    assert_eq!(set(r#"{"a": 1}"#, "/b", json!([1, 2])), r#"{"a": 1, "b": [1, 2]}"#);
    let tabs = "{\n\t\"a\": {}\n}\n";
    assert_eq!(
        set(tabs, "/a/b", json!([1])),
        "{\n\t\"a\": {\n\t\t\"b\": [\n\t\t\t1\n\t\t]\n\t}\n}\n"
    );
    assert_eq!(set("{}", "/a", json!(1)), "{\n  \"a\": 1\n}");
}

#[test]
fn block_scalars_are_replaced_whole() {
    let text = "a: |\n  one\n\n  two\n# after\nb: 1\n";
    assert_eq!(set(text, "/a", json!("x")), "a: x\n# after\nb: 1\n");
    assert_eq!(set(text, "/a", json!("p\nq\n")), "a: |\n  p\n  q\n# after\nb: 1\n");
    assert_eq!(set("a: x\nb: 1\n", "/a", json!("p\nq")), "a: |-\n  p\n  q\nb: 1\n");
}

#[test]
fn removed_entries_take_only_their_own_comments() {
    let text = "# file\na: 1\n\n# about b\nb:\n  c: 2\n  # inside b\n\n# about d\nd: 3\n";
    assert_eq!(remove(text, "/b"), "# file\na: 1\n\n# about d\nd: 3\n");
    assert_eq!(
        remove(text, "/a"),
        "# file\n\n# about b\nb:\n  c: 2\n  # inside b\n\n# about d\nd: 3\n"
    );
    assert_eq!(
        remove(text, "/b/c"),
        "# file\na: 1\n\n# about b\nb: {}\n\n# about d\nd: 3\n"
    );
    assert_eq!(remove("a: 1\nb: 2", "/b"), "a: 1");
}

#[test]
fn compact_lists_of_objects_can_be_edited() {
    let text = "l:\n  - a: 1 # one\n    # two\n    b: 2\n  - c\n";
    assert_eq!(remove(text, "/l/0/a"), "l:\n  - # two\n    b: 2\n  - c\n");
    assert_eq!(remove(text, "/l/0"), "l:\n  - c\n");
    assert_eq!(
        set(text, "/l/1", json!({ "d": 1, "e": 2 })),
        text.replace("- c", "- d: 1\n    e: 2")
    );
    let first = after(text, |document| {
        document.set(&at("/l"), json!(["new", { "a": 1, "b": 2 }, "c"]))
    });
    assert_eq!(first, text.replace("  - a: 1", "  - new\n  - a: 1"));
}

#[test]
fn keys_are_renamed_in_place() {
    let text = "a: 1\n'200': {x: 1} # ok\nc: 2\n";
    let renamed = after(text, |document| document.rename(&at("/200"), "404"));
    assert_eq!(renamed, text.replace("200", "404"));
    let renamed = after(text, |document| document.rename(&at("/a"), "201"));
    assert_eq!(renamed, text.replace("a: 1", "'201': 1"));
}

#[test]
fn impossible_edits_are_refused() {
    let text = "a: 1\nb: [x]\n";
    let error = assert_refused(text, |document| document.rename(&at("/a"), "b"));
    assert!(matches!(error, SpecError::AlreadyExists(_)));
    let error = assert_refused(text, |document| document.rename(&at("/b/0"), "c"));
    assert!(matches!(error, SpecError::NotAKey(_)));
    let error = assert_refused(text, |document| document.set(&at("/a/c"), json!(1)));
    assert!(matches!(error, SpecError::NotAContainer(_)));
    let error = assert_refused(text, |document| document.set(&at("/b/5"), json!(1)));
    assert!(matches!(error, SpecError::NotFound(_)));
    let error = assert_refused(text, |document| document.remove(&at("/c")));
    assert!(matches!(error, SpecError::NotFound(_)));
}

#[test]
fn shared_values_are_not_changed_by_accident() {
    let text = "base: &base\n  x: 1\nuse: *base\nmore:\n  <<: *base\n  y: 2\n";
    for pointer in ["/base/x", "/use/x", "/base", "/base/new", "/use/new"] {
        let error = assert_refused(text, |document| document.set(&at(pointer), json!(5)));
        assert!(matches!(error, SpecError::Shared(_)), "{pointer}");
    }
    let error = assert_refused(text, |document| document.remove(&at("/more/x")));
    assert!(matches!(error, SpecError::Shared(_)));
    let error = assert_refused(text, |document| document.remove(&at("/base")));
    assert!(matches!(error, SpecError::UnsafeEdit(_)));
    assert_eq!(set(text, "/use", json!(5)), text.replace("use: *base", "use: 5"));
    assert_eq!(set(text, "/more/x", json!(5)), format!("{text}  x: 5\n"));
    assert_eq!(set(text, "/more/y", json!(5)), text.replace("y: 2", "y: 5"));
}

#[test]
fn a_new_order_is_written() {
    assert_eq!(set("a: 1\nb: 2\n", "", json!({ "b": 2, "a": 1 })), "b: 2\na: 1\n");
}

fn at_key(key: &str) -> Pointer {
    Pointer::root().child(key)
}

fn drafts(text: &str, changes: &[Change]) -> (Draft, Draft) {
    let format = if text.starts_with('{') {
        Format::Json
    } else {
        Format::Yaml
    };
    let draft = || Draft::new(text.to_owned(), syntax::parse(text, format).unwrap(), format);
    let (mut at_once, mut in_turn) = (draft(), draft());
    let is_applied = at_once.apply_at_once(changes);
    in_turn.apply_in_turn(changes.to_vec()).unwrap();
    assert!(is_applied, "{changes:?}\n{text}");
    (at_once, in_turn)
}

fn assert_applied_at_once(text: &str, pointer: &str, value: Value) {
    let parsed = syntax::parse(text, Format::Yaml).unwrap();
    let changes = changes_to_set(&parsed.value, &at(pointer), value).unwrap();
    assert!(changes.len() > 1);
    let (at_once, in_turn) = drafts(text, &changes);
    assert_eq!(at_once.text, in_turn.text);
}

#[test]
fn several_changes_are_written_with_one_check() {
    let text = "a:\n  # about b\n  b: 1 # one\n\n  c: 2\n  # about d\n  d: 3\n\n  e: 4\n  f: 5\nz: 9\n";
    for value in [
        json!({ "b": 1, "c": 2, "d": 3, "e": 4, "f": 5, "g": 6, "h": { "i": 1 }, "j": [1] }),
        json!({ "b": 1, "f": 5 }),
        json!({ "b": 1, "e": 4, "f": 5 }),
        json!({ "d": 3, "x": 1, "y": 2, "f": 5 }),
        json!({ "b": 7, "x": 1, "c": 8, "y": 2, "f": 5, "z": 1 }),
        json!({ "x": 0, "y": 0, "c": 2, "d": 3, "e": 4, "f": 5 }),
    ] {
        assert_applied_at_once(text, "/a", value.clone());
        assert_applied_at_once(&text.replace('\n', "\r\n"), "/a", value);
    }
    let flow = "a: {b: 1, c: 2, d: 3}\nl: [1, 2, 3, 4]\n{}";
    let flow = flow.trim_end_matches("{}");
    assert_applied_at_once(flow, "/a", json!({ "x": 1, "c": 2, "y": 2, "z": 3 }));
    assert_applied_at_once(flow, "/l", json!([1, 2, 3, 4, 5, 6]));
    let json = r#"{"a": {"b": 1, "c": 2}, "d": 3}"#;
    assert_applied_at_once(json, "/a", json!({ "b": 2, "c": 2, "x": 1, "y": 2 }));
}

#[test]
fn changes_made_at_once_read_the_same_as_changes_made_in_turn() {
    let lines = |text: &str| -> Vec<String> {
        text.trim_end()
            .lines()
            .map(|line| line.trim_start().replace('"', "'"))
            .collect()
    };
    let mut random = Random(11);
    let mut applied = 0;
    for (text, format) in [(YAML, Format::Yaml), (COMPACT, Format::Yaml), (JSON, Format::Json)] {
        for _ in 0..500 {
            let draft = || Draft::new(text.to_owned(), syntax::parse(text, format).unwrap(), format);
            let (mut at_once, mut in_turn) = (draft(), draft());
            let Some((at, value)) = random_set(&mut random, &at_once.parsed.value) else {
                continue;
            };
            let changes = changes_to_set(&at_once.parsed.value, &at, value).unwrap();
            let first_root = at_once.parsed.root.collection().unwrap().children[0]
                .key_text()
                .map(at_key);
            let removes_first =
                |change: &Change| matches!(change, Change::Remove { at } if Some(at) == first_root.as_ref());
            if changes.iter().any(removes_first) || !at_once.apply_at_once(&changes) {
                continue;
            }
            applied += 1;
            in_turn.apply_in_turn(changes.clone()).unwrap();
            assert_eq!(lines(&at_once.text), lines(&in_turn.text), "{changes:?}");
        }
    }
    assert!(applied > 500, "{applied}");
}
