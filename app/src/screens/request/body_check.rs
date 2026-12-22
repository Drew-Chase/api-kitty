use kitten_contract::{Violation, validate};
use kitten_spec::{MediaType, Operation};
use serde_json::Value;

use super::form_body::described_media;
use crate::request::{BodyDraft, BodyKind, BodySource, dialect, essence, fill_body, is_json};
use crate::state::Snapshot;

const LARGEST_CHECKED_BODY: usize = 2 * 1024 * 1024;
const MOST_COMPARED_EXAMPLES: usize = 20;
const MOST_SHOWN_PROBLEMS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct BodyCheck {
    pub example: Option<String>,
    pub verdict: Option<Verdict>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Matches(String),
    Differs { title: String, details: Vec<String> },
    NotJson(String),
}

pub(super) fn check_body(snapshot: &Snapshot, operation: &Operation, body: &BodyDraft) -> BodyCheck {
    let Some(media) = described_media(operation, body) else {
        return BodyCheck::default();
    };
    if body.text.len() > LARGEST_CHECKED_BODY {
        return BodyCheck::default();
    }
    let is_json = is_json(&essence(&media.name));
    let parsed = is_json.then(|| serde_json::from_str::<Value>(&body.text));
    let value = parsed.as_ref().and_then(|parsed| parsed.as_ref().ok());
    let verdict = match &parsed {
        Some(Ok(value)) => compare_with_schema(snapshot, media, value),
        Some(Err(_)) if body.text.trim().is_empty() => None,
        Some(Err(error)) => Some(Verdict::NotJson(syntax_message(error))),
        None => None,
    };
    BodyCheck {
        example: matching_example(snapshot, operation, media, body, value),
        verdict,
    }
}

fn syntax_message(error: &serde_json::Error) -> String {
    let whole = error.to_string();
    let reason = whole.split(" at line ").next().unwrap_or_default();
    format!("Not valid JSON on line {}: {reason}", error.line())
}

fn compare_with_schema(snapshot: &Snapshot, media: &MediaType, value: &Value) -> Option<Verdict> {
    let schema = media.schema.as_ref()?;
    let name = schema_name(schema);
    let spec = &snapshot.document;
    let violations = validate(spec.value(), schema, value, dialect(spec));
    if violations.is_empty() {
        return Some(Verdict::Matches(name));
    }
    let title = match violations.len() {
        1 => format!("1 problem with {name}"),
        count => format!("{count} problems with {name}"),
    };
    let details = violations
        .iter()
        .take(MOST_SHOWN_PROBLEMS)
        .map(violation_text)
        .collect();
    Some(Verdict::Differs { title, details })
}

fn schema_name(schema: &Value) -> String {
    let reference = schema.get("$ref").and_then(Value::as_str);
    let name = reference.and_then(|reference| reference.rsplit('/').next());
    name.map_or_else(
        || "the schema".to_owned(),
        |name| name.replace("~1", "/").replace("~0", "~"),
    )
}

fn violation_text(violation: &Violation) -> String {
    match violation.instance_path.trim_start_matches('/') {
        "" => violation.message.clone(),
        place => format!("{place}: {}", violation.message),
    }
}

fn matching_example(
    snapshot: &Snapshot,
    operation: &Operation,
    media: &MediaType,
    body: &BodyDraft,
    value: Option<&Value>,
) -> Option<String> {
    let mut examples = media.examples.iter().take(MOST_COMPARED_EXAMPLES);
    let is_shown = |(name, example): &&(String, Value)| match value {
        Some(value) => value == example,
        None if BodyKind::of(&media.name) == BodyKind::File => false,
        None => {
            let source = BodySource::Example(name.clone());
            let filled = fill_body(&snapshot.document, operation, &media.name, &source);
            filled.text == body.text && filled.fields == body.fields
        }
    };
    examples.find(is_shown).map(|(name, _)| name.clone())
}

#[cfg(test)]
#[path = "../../../tests/screens/request/body_check.rs"]
mod tests;
