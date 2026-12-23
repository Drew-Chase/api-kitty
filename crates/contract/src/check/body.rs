use serde::de::IgnoredAny;
use serde_json::Value;

use super::content_type::is_json;
use super::{Check, CheckOutcome};
use crate::dialect::Dialect;
use crate::json::{declared_types, shorten};
use crate::refs;
use crate::validate::{self, Direction, Violation};

const MAX_CHECKED_BYTES: usize = 20 * 1024 * 1024;
const TOO_DEEP: &str = "recursion limit exceeded";
const BYTE_ORDER_MARK: &[u8] = b"\xEF\xBB\xBF";

pub(super) fn check(
    root: &Value,
    media: Option<&Value>,
    body: &[u8],
    content_type: Option<&str>,
    dialect: Dialect,
) -> Check {
    let Some(media) = media else {
        return skipped("The content type isn't one the spec describes");
    };
    let Some(schema) = media.get("schema") else {
        return skipped("The spec has no schema for this content type");
    };
    let subject = match refs::reference_of(schema) {
        Some(reference) => format!("the {} schema", shorten(&refs::name_of(reference))),
        None => "the schema".to_owned(),
    };
    if body.is_empty() {
        return failed(&subject, "The body is empty".to_owned());
    }
    if body.len() > MAX_CHECKED_BYTES {
        return skipped("The body is larger than 20 MB");
    }
    let instance = match read(root, schema, body, content_type) {
        Ok(instance) => instance,
        Err(check) => return check,
    };
    let outcome = validate::run(root, schema, &instance, dialect, Direction::Response);
    if !outcome.violations.is_empty() {
        let mut check = Check::new(format!("Body doesn't match {subject}"), CheckOutcome::Failed);
        check.details = outcome.violations.iter().map(describe).collect();
        return check;
    }
    if let Some(missing) = outcome.missing_references.first() {
        let missing = shorten(missing);
        return skipped(&format!("The spec refers to {missing}, which doesn't exist"));
    }
    if !outcome.complete {
        return skipped("The schema is too deep or too complex to check completely");
    }
    Check::new(format!("Body matches {subject}"), CheckOutcome::Passed)
}

fn read(root: &Value, schema: &Value, body: &[u8], content_type: Option<&str>) -> Result<Value, Check> {
    let body = body.strip_prefix(BYTE_ORDER_MARK).unwrap_or(body);
    if content_type.is_none_or(is_json) {
        return serde_json::from_slice(body).map_err(|error| unread(body, &error));
    }
    let expects_text = refs::follow(root, schema).is_some_and(|schema| declared_types(schema) == ["string"]);
    match std::str::from_utf8(body) {
        Ok(text) if expects_text => Ok(Value::String(text.to_owned())),
        _ => Err(skipped("Only JSON and plain text bodies can be checked")),
    }
}

fn unread(body: &[u8], error: &serde_json::Error) -> Check {
    let reason = error.to_string();
    if !reason.starts_with(TOO_DEEP) {
        return invalid(reason);
    }
    match serde_json::from_slice::<IgnoredAny>(body) {
        Ok(_) => skipped("The body is nested too deeply to check"),
        Err(error) => invalid(error.to_string()),
    }
}

fn invalid(reason: String) -> Check {
    Check::new("Body is not valid JSON", CheckOutcome::Failed).with_detail(reason)
}

fn describe(violation: &Violation) -> String {
    match violation.instance_path.as_str() {
        "" => format!("The body {}", violation.message),
        path => format!("{path}: {}", violation.message),
    }
}

fn skipped(title: &str) -> Check {
    Check::new(title, CheckOutcome::Skipped)
}

fn failed(subject: &str, detail: String) -> Check {
    Check::new(format!("Body doesn't match {subject}"), CheckOutcome::Failed).with_detail(detail)
}

#[cfg(test)]
#[path = "../../tests/check/body.rs"]
mod tests;
