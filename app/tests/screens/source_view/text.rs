use super::{Hunk, LineEndings, format_json};

#[test]
fn line_endings_survive_a_round_trip() {
    let file = "a: 1\r\nb: 2\r\n";
    let endings = LineEndings::of(file);
    assert_eq!(endings, LineEndings::Crlf);
    let shown = endings.to_editor(file);
    assert_eq!(shown, "a: 1\nb: 2\n");
    assert_eq!(endings.to_file(&shown), file);
    assert_eq!(endings.to_file("a: 1\nnew\r\nb: 2\n"), "a: 1\r\nnew\r\nb: 2\r\n");
}

#[test]
fn mixed_line_endings_are_left_as_they_are() {
    let file = "a: 1\r\nb: 2\n";
    let endings = LineEndings::of(file);
    assert_eq!(endings, LineEndings::Mixed);
    assert_eq!(endings.to_file(&endings.to_editor(file)), file);
}

#[test]
fn pasted_windows_lines_do_not_mix_into_a_unix_file() {
    assert_eq!(LineEndings::Lf.to_file("a\r\nb\n"), "a\nb\n");
}

#[test]
fn the_cursor_stays_on_its_text_when_something_above_it_changes() {
    let old = "title: One\nsummary: Get\n";
    let new = "title: Much longer\nsummary: Get\n";
    let hunk = Hunk::between(old, new);
    let cursor = old.find("Get").unwrap();
    assert_eq!(hunk.carry(old, new, cursor), new.find("Get").unwrap());
    assert_eq!(hunk.carry(old, new, 3), 3);
}

#[test]
fn a_cursor_inside_a_rewritten_part_keeps_its_line_and_column() {
    let old = "{\"a\":1,\n\"bb\":2}";
    let new = "{\n  \"a\": 1,\n  \"bb\": 2\n}";
    let hunk = Hunk::between(old, new);
    assert_eq!(
        hunk.carry(old, new, old.find("bb").unwrap()),
        new.find("\"a\"").unwrap() - 1
    );
}

#[test]
fn lines_added_above_the_view_move_it_along() {
    let old = "a\nb\nc\nd\ne\n";
    let new = "a\nx\ny\nb\nc\nd\ne\n";
    let hunk = Hunk::between(old, new);
    assert_eq!(hunk.lines_added_above(old, new, 4), 2);
    assert_eq!(hunk.lines_added_above(old, new, 0), 0);
}

#[test]
fn hunks_stay_on_character_boundaries() {
    let hunk = Hunk::between("name: é", "name: è");
    assert_eq!((hunk.start, hunk.old_end, hunk.new_end), (6, 8, 8));
}

#[test]
fn json_is_laid_out_without_touching_its_values() {
    let written = "{\"a\":[1.50, \"x,:{\\\"\"],\"b\":{ },\"c\":[]}\n";
    let formatted = format_json(written);
    let expected = "{\n  \"a\": [\n    1.50,\n    \"x,:{\\\"\"\n  ],\n  \"b\": {},\n  \"c\": []\n}\n";
    assert_eq!(formatted, expected);
    assert_eq!(format_json(&formatted), formatted);
}

#[test]
fn json_formatting_keeps_windows_lines() {
    assert_eq!(format_json("{\"a\":1}\r\n"), "{\r\n  \"a\": 1\r\n}\r\n");
}
