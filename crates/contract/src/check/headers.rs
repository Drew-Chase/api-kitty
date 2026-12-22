use serde_json::Value;

use super::{Check, CheckOutcome, ReceivedResponse};
use crate::json::shorten;
use crate::refs;

const MAX_LISTED_HEADERS: usize = 20;

pub(super) fn check(root: &Value, response: &Value, received: &ReceivedResponse) -> Option<Check> {
    let declared = response.get("headers")?.as_object()?;
    let required: Vec<&String> = declared
        .iter()
        .filter(|(name, header)| !name.eq_ignore_ascii_case("content-type") && is_required(root, header))
        .map(|(name, _)| name)
        .collect();
    if required.is_empty() {
        return None;
    }
    let missing: Vec<String> = required
        .into_iter()
        .filter(|name| received.header(name).is_none())
        .take(MAX_LISTED_HEADERS)
        .map(|name| format!("{} is missing", shorten(name)))
        .collect();
    Some(match missing.is_empty() {
        true => Check::new("Required headers are present", CheckOutcome::Passed),
        false => Check {
            details: missing,
            ..Check::new("Required headers are missing", CheckOutcome::Failed)
        },
    })
}

fn is_required(root: &Value, header: &Value) -> bool {
    refs::follow(root, header).and_then(|header| header.get("required")) == Some(&Value::Bool(true))
}

#[cfg(test)]
#[path = "../../tests/check/headers.rs"]
mod tests;
