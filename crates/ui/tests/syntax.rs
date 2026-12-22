use super::{Token, json_ends_in_string, json_tokens};

fn words(line: &str) -> Vec<(&str, Token)> {
    json_tokens(line, false)
        .into_iter()
        .map(|(range, token)| (&line[range], token))
        .collect()
}

#[test]
fn keys_differ_from_text() {
    assert_eq!(
        words(r#""cat" : "Biscuit","#),
        [
            (r#""cat""#, Token::Key),
            (":", Token::Punctuation),
            (r#""Biscuit""#, Token::Text),
            (",", Token::Punctuation)
        ]
    );
}

#[test]
fn numbers_and_literals_are_found() {
    assert_eq!(
        words("[-1.5e+3, true, null]"),
        [
            ("[", Token::Punctuation),
            ("-1.5e+3", Token::Number),
            (",", Token::Punctuation),
            ("true", Token::Literal),
            (",", Token::Punctuation),
            ("null", Token::Literal),
            ("]", Token::Punctuation)
        ]
    );
}

#[test]
fn escaped_quotes_stay_inside_the_text() {
    assert_eq!(words(r#""a \" b""#), [(r#""a \" b""#, Token::Text)]);
}

#[test]
fn ranges_stay_on_character_boundaries() {
    for line in [
        "\"pur\u{e9} \u{1f431}\" \u{1f431} 1",
        "\"unfinished \u{1f431}",
        "\"ends with \\",
    ] {
        for (range, _) in json_tokens(line, false) {
            assert!(line.get(range).is_some());
        }
    }
}

#[test]
fn a_continued_line_starts_inside_the_text() {
    let line = r#"rest", 1"#;
    let tokens = json_tokens(line, true);
    assert_eq!(tokens[0], (0..5, Token::Text));
    assert_eq!(tokens[2], (7..8, Token::Number));
}

#[test]
fn an_open_text_is_carried_over() {
    assert!(json_ends_in_string(r#"{"a": "b"#, false));
    assert!(!json_ends_in_string(r#"b"}"#, true));
    assert!(json_ends_in_string(r#""a \""#, false));
}
