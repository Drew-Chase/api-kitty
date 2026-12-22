use serde_json::json;

use super::*;

#[test]
fn lines_join_into_paragraphs_and_lists_stay_apart() {
    let text = "Books a cat.\nThe cat decides.\n\n- one\n- two\n1. three\u{7}";
    assert_eq!(
        paragraphs(text),
        ["Books a cat. The cat decides.", "- one", "- two", "1. three"]
    );
}

#[test]
fn very_long_text_is_cut_with_a_note() {
    let text = "a\n\n".repeat(30_000);
    let found = paragraphs(&text);
    assert!(found.len() <= MOST_PARAGRAPHS + 1);
    assert_eq!(found.last().unwrap(), "The rest of this text is in the source view.");
}

#[test]
fn finds_named_schemas_inside_a_schema() {
    let schema = json!({
        "type": "array",
        "items": { "allOf": [{ "$ref": "#/components/schemas/Cat" }, { "$ref": "#/components/schemas/a~1b" }] },
        "properties": { "again": { "$ref": "#/components/schemas/Cat" } },
    });
    assert_eq!(linked_schemas(&schema), ["Cat", "a/b"]);
    assert!(linked_schemas(&json!({ "$ref": "other.yaml#/x" })).is_empty());
}
