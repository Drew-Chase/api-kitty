use serde_json::Value;

use super::style::{Notation, Quote, Style};
use crate::syntax::{ScalarStyle, scalar::resolve_plain};

pub(super) fn key(text: &str, style: &Style, old: Option<ScalarStyle>, in_flow: bool) -> String {
    string(text, style, old, in_flow)
}

pub(super) fn string(text: &str, style: &Style, old: Option<ScalarStyle>, in_flow: bool) -> String {
    if style.notation != Notation::Yaml {
        return double_quoted(text);
    }
    let was_quoted = matches!(old, Some(ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted));
    if !was_quoted && is_safe_plain(text, in_flow) {
        return text.to_owned();
    }
    let wants_double = match old {
        Some(ScalarStyle::SingleQuoted) => false,
        Some(ScalarStyle::DoubleQuoted) => true,
        _ => style.quote == Quote::Double,
    };
    if wants_double || !text.chars().all(is_printable) {
        double_quoted(text)
    } else {
        format!("'{}'", text.replace('\'', "''"))
    }
}

pub(super) fn literal_header(text: &str) -> Option<&'static str> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    let starts_with_text = body.starts_with(|first: char| !first.is_whitespace());
    let has_readable_lines = body
        .split('\n')
        .all(|line| line.chars().all(is_printable) && (line.is_empty() || !line.trim().is_empty()));
    let is_suitable = text.contains('\n') && starts_with_text && has_readable_lines && !body.ends_with('\n');
    is_suitable.then_some(if text.ends_with('\n') { "|" } else { "|-" })
}

fn is_safe_plain(text: &str, in_flow: bool) -> bool {
    let resolves_to_itself = resolve_plain(text).is_string() && !means_something_in_yaml_1_1(text);
    let first = text.chars().next();
    let starts_safely = first.is_some_and(|first| !first.is_whitespace() && !"-?:,[]{}#&*!|>'\"%@`=<".contains(first));
    let is_marker = text.starts_with("...");
    let has_syntax = text.contains(": ") || text.contains(" #") || text.ends_with([':', ' ']);
    let has_flow_syntax = in_flow && text.contains([',', '[', ']', '{', '}']);
    resolves_to_itself
        && starts_safely
        && !is_marker
        && !has_syntax
        && !has_flow_syntax
        && text.chars().all(is_printable)
}

fn means_something_in_yaml_1_1(text: &str) -> bool {
    let is_boolean = ["y", "yes", "n", "no", "on", "off"]
        .iter()
        .any(|word| text.eq_ignore_ascii_case(word));
    let looks_like_time_or_number = text.starts_with(|first: char| first.is_ascii_digit() || "+.".contains(first))
        && text.contains([':', '-', '_', '+'])
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || ":-_+.TtZz ".contains(character));
    let is_special_float = [".inf", "+.inf", ".nan"]
        .iter()
        .any(|word| text.eq_ignore_ascii_case(word));
    is_boolean
        || looks_like_time_or_number
        || is_special_float
        || looks_like_grouped_number(text)
        || has_radix_prefix(text)
}

fn looks_like_grouped_number(text: &str) -> bool {
    text.starts_with(|first: char| first.is_ascii_digit() || "+.".contains(first))
        && text.contains(['_', ','])
        && text
            .chars()
            .all(|character| character.is_ascii_digit() || "_,.eE+-".contains(character))
}

fn has_radix_prefix(text: &str) -> bool {
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text).to_ascii_lowercase();
    [("0b", 2), ("0o", 8), ("0x", 16)].into_iter().any(|(prefix, radix)| {
        unsigned.strip_prefix(prefix).is_some_and(|digits| {
            let is_digit = |character: char| character.is_digit(radix) || "_,".contains(character);
            !digits.is_empty() && digits.chars().all(is_digit)
        })
    })
}

fn is_printable(character: char) -> bool {
    let is_line_break = matches!(character, '\u{85}' | '\u{2028}' | '\u{2029}');
    let is_byte_order_mark = character == '\u{feff}';
    let is_noncharacter = matches!(character, '\u{fffe}' | '\u{ffff}');
    !character.is_control() && !is_line_break && !is_byte_order_mark && !is_noncharacter
}

pub(super) fn double_quoted(text: &str) -> String {
    let escaped = Value::from(text).to_string();
    let is_unprintable = |character: char| !is_printable(character);
    if !escaped.contains(is_unprintable) {
        return escaped;
    }
    escaped
        .chars()
        .map(|character| match character {
            printable if is_printable(printable) => printable.to_string(),
            hidden => format!("\\u{:04x}", hidden as u32),
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/edit/quoting.rs"]
mod tests;
