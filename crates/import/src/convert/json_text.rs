use serde_json::Value;

use super::variables::{Lookup, Scope, variable_at};

pub(crate) fn read(text: &str, scope: &Scope) -> Option<Value> {
    serde_json::from_str(&plain_json(text, |name| scope.find(name))).ok()
}

pub(crate) fn read_keeping_variables(text: &str) -> Option<Value> {
    let kept = |name: &str| Lookup::Known(format!("{{{{{name}}}}}"));
    serde_json::from_str(&plain_json(text, kept)).ok()
}

fn plain_json(text: &str, find: impl Fn(&str) -> Lookup) -> String {
    let mut plain = String::with_capacity(text.len());
    let mut in_string = false;
    let mut at = 0;
    while let Some(character) = text[at..].chars().next() {
        let rest = &text[at..];
        if character == '{'
            && let Some((name, end)) = variable_at(text, at)
        {
            let value = find(name);
            plain.push_str(&if in_string {
                inside_string(name, value)
            } else {
                as_value(value)
            });
            at = end;
            continue;
        }
        if in_string && character == '\\' {
            let escaped: String = rest.chars().take(2).collect();
            plain.push_str(&escaped);
            at += escaped.len();
            continue;
        }
        if !in_string && let Some(length) = comment_length(rest) {
            at += length;
            continue;
        }
        if character == '"' {
            in_string = !in_string;
        }
        if !in_string && matches!(character, ']' | '}') {
            drop_trailing_comma(&mut plain);
        }
        plain.push(character);
        at += character.len_utf8();
    }
    plain
}

fn drop_trailing_comma(plain: &mut String) {
    let before = plain.trim_end();
    if before.ends_with(',') {
        plain.truncate(before.len() - 1);
    }
}

fn comment_length(text: &str) -> Option<usize> {
    if text.starts_with("//") {
        return Some(text.find('\n').unwrap_or(text.len()));
    }
    let inside = text.strip_prefix("/*")?;
    Some(inside.find("*/").map_or(text.len(), |end| end + 4))
}

fn inside_string(name: &str, value: Lookup) -> String {
    let text = match value {
        Lookup::Known(value) => value,
        Lookup::Secret => return String::new(),
        Lookup::Missing => placeholder(name),
    };
    let quoted = Value::from(text).to_string();
    quoted[1..quoted.len() - 1].to_owned()
}

fn as_value(value: Lookup) -> String {
    match value {
        Lookup::Known(value) if serde_json::from_str::<Value>(&value).is_ok() => value,
        Lookup::Known(value) => Value::from(value).to_string(),
        Lookup::Secret => "\"\"".to_owned(),
        Lookup::Missing => "null".to_owned(),
    }
}

pub(crate) fn placeholder(name: &str) -> String {
    format!("<{name}>")
}

#[cfg(test)]
#[path = "../../tests/convert/json_text.rs"]
mod tests;
