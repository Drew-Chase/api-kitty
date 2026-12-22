use serde_json::Value;

use crate::pattern;

const MAX_TEXT_LENGTH: u64 = 1_000;
const LARGEST_EXACT_FLOAT: f64 = 9e15;

pub(super) fn text(schema: &Value) -> Value {
    let format = schema.get("format").and_then(Value::as_str);
    if let Some(sample) = format.and_then(sample_for_format) {
        return sample.into();
    }
    let minimum = schema.get("minLength").and_then(Value::as_u64).unwrap_or(0);
    let maximum = schema.get("maxLength").and_then(Value::as_u64).unwrap_or(u64::MAX);
    let mut text = patterned_text(schema).unwrap_or_else(|| "string".to_owned());
    let length = text.chars().count() as u64;
    let target = length.max(minimum).min(maximum).min(MAX_TEXT_LENGTH);
    if target < length {
        text = text.chars().take(target as usize).collect();
    } else {
        text.extend(std::iter::repeat_n('a', (target - length) as usize));
    }
    text.into()
}

fn sample_for_format(format: &str) -> Option<&'static str> {
    Some(match format {
        "date-time" => "2027-01-09T14:00:00Z",
        "date" => "2027-01-09",
        "time" => "14:00:00Z",
        "email" => "cat@example.com",
        "uuid" => "7d1f0c52-1a7e-4c3b-9f0e-2b6d8a4c1e90",
        "uri" => "https://example.com",
        "hostname" => "example.com",
        "ipv4" => "192.0.2.1",
        "ipv6" => "2001:db8::1",
        "byte" => "aGVsbG8=",
        "password" => "password",
        _ => return None,
    })
}

fn patterned_text(schema: &Value) -> Option<String> {
    let source = schema.get("pattern")?.as_str()?;
    let prefix: String = source
        .strip_prefix('^')?
        .chars()
        .take_while(|character| character.is_ascii_alphanumeric() || "_-/:".contains(*character))
        .collect();
    let regex = pattern::compile(source)?;
    ["string", "1", "123", ""]
        .into_iter()
        .map(|suffix| format!("{prefix}{suffix}"))
        .find(|candidate| regex.is_match(candidate))
}

pub(super) fn integer(schema: &Value) -> Value {
    let chosen = choose(schema, 1.0, f64::ceil, f64::floor);
    Value::from(chosen.clamp(-LARGEST_EXACT_FLOAT, LARGEST_EXACT_FLOAT) as i64)
}

pub(super) fn number(schema: &Value) -> Value {
    let chosen = choose(schema, 0.5, |value| value, |value| value);
    match chosen.fract() == 0.0 && chosen.abs() <= LARGEST_EXACT_FLOAT {
        true => Value::from(chosen as i64),
        false => Value::from(chosen),
    }
}

fn choose(schema: &Value, gap: f64, round_up: fn(f64) -> f64, round_down: fn(f64) -> f64) -> f64 {
    let read = |keyword: &str| schema.get(keyword).and_then(Value::as_f64);
    let flagged = |keyword: &str| schema.get(keyword) == Some(&Value::Bool(true));
    let lowest = read("exclusiveMinimum").map(|limit| limit + gap).or_else(|| {
        read("minimum").map(|limit| match flagged("exclusiveMinimum") {
            true => limit + gap,
            false => limit,
        })
    });
    let highest = read("exclusiveMaximum").map(|limit| limit - gap).or_else(|| {
        read("maximum").map(|limit| match flagged("exclusiveMaximum") {
            true => limit - gap,
            false => limit,
        })
    });
    let lowest = lowest.map(round_up);
    let highest = highest.map(round_down);
    let start = lowest.unwrap_or_else(|| highest.map_or(1.0, |highest| highest.min(1.0)));
    let step = read("multipleOf").filter(|step| *step > 0.0);
    let chosen = step.map_or(start, |step| (start / step).ceil() * step);
    let chosen = highest.map_or(chosen, |highest| chosen.min(highest));
    if chosen.is_finite() { chosen } else { 0.0 }
}

#[cfg(test)]
#[path = "../../tests/example/scalars.rs"]
mod tests;
