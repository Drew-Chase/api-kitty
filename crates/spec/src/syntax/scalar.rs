use serde_json::{Number, Value};

pub(crate) fn resolve_plain(text: &str) -> Value {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Value::Null,
        "true" | "True" | "TRUE" => Value::Bool(true),
        "false" | "False" | "FALSE" => Value::Bool(false),
        _ => number(text).map_or_else(|| Value::String(text.to_owned()), Value::Number),
    }
}

pub(crate) fn number(text: &str) -> Option<Number> {
    if let Some(digits) = text.strip_prefix("0x") {
        return prefixed_integer(digits, 16);
    }
    if let Some(digits) = text.strip_prefix("0o") {
        return prefixed_integer(digits, 8);
    }
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let starts_numeric = unsigned
        .strip_prefix('.')
        .unwrap_or(unsigned)
        .starts_with(|first: char| first.is_ascii_digit());
    let numeric_only = unsigned
        .bytes()
        .all(|byte| byte.is_ascii_digit() || b".eE+-".contains(&byte));
    if !starts_numeric || !numeric_only {
        return None;
    }
    let positive = text.strip_prefix('+').unwrap_or(text);
    positive
        .parse::<i64>()
        .map(Number::from)
        .or_else(|_| positive.parse::<u64>().map(Number::from))
        .ok()
        .or_else(|| positive.parse::<f64>().ok().and_then(Number::from_f64))
}

fn prefixed_integer(digits: &str, radix: u32) -> Option<Number> {
    let only_digits = digits.chars().all(|digit| digit.is_digit(radix));
    only_digits
        .then(|| u64::from_str_radix(digits, radix).ok().map(Number::from))
        .flatten()
}

#[cfg(test)]
#[path = "../../tests/syntax/scalar.rs"]
mod tests;
