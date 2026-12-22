use std::ops::Range;

use gpui_kit::Hsla;

use crate::theme::Colors;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token {
    Key,
    Text,
    Number,
    Literal,
    Punctuation,
}

impl Token {
    pub(crate) fn color(self, colors: &Colors) -> Hsla {
        match self {
            Self::Key => colors.syn_key,
            Self::Text => colors.syn_string,
            Self::Number => colors.syn_number,
            Self::Literal => colors.syn_bool,
            Self::Punctuation => colors.muted,
        }
    }
}

pub(crate) fn json_tokens(line: &str, starts_in_string: bool) -> Vec<(Range<usize>, Token)> {
    let bytes = line.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    if starts_in_string {
        at = string_end(bytes, 0);
        tokens.push((0..at, Token::Text));
    }
    while at < bytes.len() {
        let end = match bytes[at] {
            b'"' => string_end(bytes, at + 1),
            byte if is_word(byte) => run_end(bytes, at, is_word),
            _ => at + 1,
        };
        if let Some(token) = classify(&line.as_bytes()[at..end], &bytes[end..]) {
            tokens.push((at..end, token));
        }
        at = end;
    }
    tokens
}

fn classify(word: &[u8], rest: &[u8]) -> Option<Token> {
    match word {
        [b'"', ..] => {
            let next = rest.iter().find(|byte| !byte.is_ascii_whitespace());
            Some(if next == Some(&b':') { Token::Key } else { Token::Text })
        }
        b"true" | b"false" | b"null" => Some(Token::Literal),
        [b'{' | b'}' | b'[' | b']' | b',' | b':'] => Some(Token::Punctuation),
        [b'-' | b'0'..=b'9', ..] => Some(Token::Number),
        _ => None,
    }
}

pub(crate) fn json_ends_in_string(line: &str, starts_in_string: bool) -> bool {
    let bytes = line.as_bytes();
    let mut inside = starts_in_string;
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if inside => at += 1,
            b'"' => inside = !inside,
            _ => {}
        }
        at += 1;
    }
    inside
}

fn string_end(bytes: &[u8], content_start: usize) -> usize {
    let mut at = content_start;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

fn run_end(bytes: &[u8], start: usize, belongs: impl Fn(u8) -> bool) -> usize {
    start + bytes[start..].iter().take_while(|byte| belongs(**byte)).count()
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'+' | b'.' | b'_')
}

#[cfg(test)]
#[path = "../tests/syntax.rs"]
mod tests;
