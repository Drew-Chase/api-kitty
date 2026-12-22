use super::{CodeLanguage, LONGEST_ROW, TextDocument};

fn document(text: &str) -> TextDocument {
    TextDocument::new(text.to_owned(), CodeLanguage::Json)
}

#[test]
fn every_line_is_a_numbered_row() {
    let document = document("one\r\ntwo\n\nfour");
    let rows: Vec<_> = (0..document.rows.len()).map(|row| document.row_text(row)).collect();
    assert_eq!(rows, ["one", "two", "", "four"]);
    assert!(
        document
            .rows
            .iter()
            .enumerate()
            .all(|(index, row)| row.line_number == Some(index + 1))
    );
}

#[test]
fn empty_text_has_one_empty_row() {
    let document = document("");
    assert_eq!(document.rows.len(), 1);
    assert_eq!(document.selected_text(0..0), "");
}

#[test]
fn long_lines_continue_without_a_number_and_lose_nothing() {
    let line = "\u{1f431}x".repeat(LONGEST_ROW);
    let document = document(&line);
    let joined: String = (0..document.rows.len()).map(|row| document.row_text(row)).collect();
    assert!(document.rows.len() > 2);
    assert_eq!(joined, line);
    assert_eq!(document.rows.iter().filter(|row| row.line_number.is_some()).count(), 1);
}

#[test]
fn escapes_are_not_split_across_rows() {
    let line = format!("\"{}\\\" more\"", "x".repeat(LONGEST_ROW - 2));
    let document = document(&line);
    assert!(!document.row_text(0).ends_with('\\'));
    assert!(document.rows[1].starts_in_string);
}

#[test]
fn copying_keeps_the_original_line_endings() {
    let document = document("one\r\ntwo\r\nthree");
    assert_eq!(document.selected_text(0..1), "one\r\ntwo");
}
