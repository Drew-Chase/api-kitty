use regex::{Regex, RegexBuilder};

const MAX_PATTERN_LENGTH: usize = 2_000;
const MAX_COMPILED_BYTES: usize = 1 << 20;

pub(crate) fn compile(pattern: &str) -> Option<Regex> {
    if pattern.len() > MAX_PATTERN_LENGTH {
        return None;
    }
    RegexBuilder::new(&translate(pattern))
        .size_limit(MAX_COMPILED_BYTES)
        .dfa_size_limit(MAX_COMPILED_BYTES)
        .build()
        .ok()
}

fn translate(ecma: &str) -> String {
    let mut translated = String::with_capacity(ecma.len());
    let mut characters = ecma.chars();
    let mut in_class = false;
    let mut previous_was_hyphen = false;
    while let Some(character) = characters.next() {
        let is_hyphen = character == '-';
        match character {
            '\\' => match characters.next() {
                Some(escaped) => translate_escape(escaped, in_class, &mut translated),
                None => translated.push('\\'),
            },
            '[' if in_class => translated.push_str("\\["),
            '&' | '~' if in_class => {
                translated.push('\\');
                translated.push(character);
            }
            '-' if in_class && previous_was_hyphen => translated.push_str("\\-"),
            '[' => {
                in_class = true;
                translated.push('[');
            }
            ']' => {
                in_class = false;
                translated.push(']');
            }
            other => translated.push(other),
        }
        previous_was_hyphen = is_hyphen;
    }
    translated
}

fn translate_escape(escaped: char, in_class: bool, translated: &mut String) {
    match escaped {
        'd' => translated.push_str("[0-9]"),
        'D' => translated.push_str("[^0-9]"),
        'w' => translated.push_str("[0-9A-Za-z_]"),
        'W' => translated.push_str("[^0-9A-Za-z_]"),
        'b' if in_class => translated.push_str("\\x08"),
        'b' => translated.push_str("(?-u:\\b)"),
        other => {
            translated.push('\\');
            translated.push(other);
        }
    }
}

#[cfg(test)]
#[path = "../tests/pattern.rs"]
mod tests;
