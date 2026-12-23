mod body;
mod content_type;
mod headers;
mod status;

use serde_json::Value;

use crate::dialect::Dialect;
use crate::refs;

pub struct ReceivedResponse<'a> {
    pub method: &'a str,
    pub status: u16,
    pub headers: &'a [(String, String)],
    pub body: &'a [u8],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckOutcome {
    Passed,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub title: String,
    pub outcome: CheckOutcome,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseReport {
    pub described: bool,
    pub checks: Vec<Check>,
}

impl Check {
    fn new(title: impl Into<String>, outcome: CheckOutcome) -> Self {
        Check {
            title: title.into(),
            outcome,
            details: Vec::new(),
        }
    }

    fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.details.push(detail.into());
        self
    }
}

impl ReceivedResponse<'_> {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

pub fn check_response(
    root: &Value,
    operation: &Value,
    received: &ReceivedResponse,
    dialect: Dialect,
) -> ResponseReport {
    let status = received.status;
    let Some(declared) = status::find(operation, status) else {
        let title = format!("Status {status} is not in the spec");
        return ResponseReport {
            described: false,
            checks: vec![Check::new(title, CheckOutcome::Failed)],
        };
    };
    let title = format!("Status {status} is described in the spec");
    let mut checks = vec![Check::new(title, CheckOutcome::Passed)];
    match refs::follow(root, declared) {
        Some(response) => {
            checks.extend(check_content(root, response, received, dialect));
            checks.extend(headers::check(root, response, received));
        }
        None => checks.push(Check::new(
            "The spec's reference for this response can't be followed",
            CheckOutcome::Skipped,
        )),
    }
    ResponseReport {
        described: true,
        checks,
    }
}

fn check_content(root: &Value, response: &Value, received: &ReceivedResponse, dialect: Dialect) -> Vec<Check> {
    let content = response
        .get("content")
        .and_then(Value::as_object)
        .filter(|content| !content.is_empty());
    let Some(content) = content else {
        let unexpected_body = !received.body.is_empty();
        let title = "The spec describes no body for this response";
        return unexpected_body
            .then(|| Check::new(title, CheckOutcome::Skipped))
            .into_iter()
            .collect();
    };
    let content_type = received.header("content-type");
    if received.method.eq_ignore_ascii_case("HEAD") {
        let mut checks = vec![Check::new(
            "A HEAD response has no body to check",
            CheckOutcome::Skipped,
        )];
        if content_type.is_some() {
            let matched = content_type::find(content, content_type).is_some();
            checks.push(content_type::check(content, matched, content_type));
        }
        return checks;
    }
    let media = content_type::find(content, content_type);
    let body = body::check(root, media, received.body, content_type, dialect);
    vec![body, content_type::check(content, media.is_some(), content_type)]
}

#[cfg(test)]
#[path = "../tests/check.rs"]
mod tests;
