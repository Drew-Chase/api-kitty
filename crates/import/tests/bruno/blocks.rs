use super::*;

#[test]
fn quoted_values_can_hold_closing_braces() {
    let text = "headers {\n  a: '''\n    {\n}\n  '''\n  ~b: 2\n  \"x:y\": 3\n}\n";
    let found = Blocks::read(text).unwrap().fields("headers");
    let found: Vec<_> = found
        .iter()
        .map(|field| (field.name.as_str(), field.value.as_str(), field.enabled))
        .collect();
    assert_eq!(found, [("a", "  {\n}", true), ("b", "2", false), ("x:y", "3", true)]);
}

#[test]
fn a_block_that_never_ends_is_an_error() {
    let error = Blocks::read("meta {\n  name: a\n").err().unwrap();
    assert_eq!(error, "line 1: The meta block isn't closed.");
}

#[test]
fn windows_line_endings_are_read() {
    let blocks = Blocks::read("get {\r\n  url: a\r\n}\r\n").unwrap();
    assert_eq!(value_of(&blocks.fields("get"), "url"), "a");
}

#[test]
fn odd_text_does_not_panic() {
    for text in [
        "{",
        "a {\n'''",
        "é {\n}\n",
        "x {\n  \"é\n  \"a\\\": b\n  @description(\n}\n",
        "[\n]",
    ] {
        if let Ok(blocks) = Blocks::read(text) {
            blocks.blocks.iter().for_each(|block| drop(fields(&block.text)));
        }
    }
}
