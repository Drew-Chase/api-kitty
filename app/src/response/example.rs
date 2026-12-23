use kitten_spec::{Document, MediaType, Operation, Pointer, Response, SpecError};
use serde_json::{Map, Value, json};
use thiserror::Error;

use super::Answer;
use crate::request::{essence, is_json};
use crate::state::OperationKey;

const EARLIER_EXAMPLE: &str = "default";

#[derive(Debug, Error)]
pub enum ExampleError {
    #[error("There is no response to save yet. Send the request first.")]
    NoResponse,
    #[error("The response has no body to save.")]
    NoBody,
    #[error("The response was too large to download in full, so it can't be saved as an example.")]
    Truncated,
    #[error("The response isn't text, so it can't be saved as an example.")]
    NotText,
    #[error("The response has no Content-Type header, so the spec has no place for its body.")]
    NoContentType,
    #[error("This operation is no longer in the spec.")]
    OperationGone,
    #[error("An example called \"{0}\" already exists. Choose another name.")]
    NameTaken(String),
    #[error("The spec's \"examples\" for this response isn't a map of named examples. Correct it, then save again.")]
    UnreadableExamples,
    #[error("Give the example a name.")]
    NoName,
    #[error(transparent)]
    Spec(#[from] SpecError),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedExample {
    pub pointer: Pointer,
    pub hid_secrets: bool,
}

pub(crate) fn write_example(
    spec: &mut Document,
    key: &OperationKey,
    answer: &Answer,
    name: &str,
) -> Result<SavedExample, ExampleError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ExampleError::NoName);
    }
    let content_type = content_type(answer)?;
    let (body, hid_secrets) = example_body(answer, &content_type)?;
    let operations = spec.operations();
    let operation = operations
        .iter()
        .find(|operation| OperationKey::of(operation) == *key)
        .ok_or(ExampleError::OperationGone)?;
    let entry = json!({ "value": body });
    let pointer = match described_response(operation, answer.response.status) {
        Some(response) => add_to_response(spec, response, &content_type, name, entry)?,
        None => add_response(spec, operation, answer, &content_type, name, entry)?,
    };
    Ok(SavedExample { pointer, hid_secrets })
}

fn content_type(answer: &Answer) -> Result<String, ExampleError> {
    let mut headers = answer.response.headers.iter();
    let found = headers.find(|(name, _)| name.eq_ignore_ascii_case("content-type"));
    let essence = found.map(|(_, value)| essence(value)).unwrap_or_default();
    if essence.is_empty() {
        return Err(ExampleError::NoContentType);
    }
    Ok(essence)
}

fn example_body(answer: &Answer, content_type: &str) -> Result<(Value, bool), ExampleError> {
    let response = &answer.response;
    if response.body.is_empty() {
        return Err(ExampleError::NoBody);
    }
    if response.truncated {
        return Err(ExampleError::Truncated);
    }
    let text = std::str::from_utf8(&response.body).map_err(|_| ExampleError::NotText)?;
    let parsed: Option<Value> = is_json(content_type).then(|| serde_json::from_str(text).ok()).flatten();
    if let Some(mut body) = parsed {
        let hid_secrets = answer.redactor.hide_in_value(&mut body);
        return Ok((body, hid_secrets));
    }
    let shown = answer.redactor.hide_in_text(text);
    let hid_secrets = shown != text;
    Ok((Value::String(shown), hid_secrets))
}

fn described_response(operation: &Operation, status: u16) -> Option<&Response> {
    let exact = status.to_string();
    let range = format!("{}XX", status / 100);
    let find = |wanted: &str| {
        let mut responses = operation.responses.iter();
        responses.find(|response| response.status.eq_ignore_ascii_case(wanted))
    };
    find(&exact).or_else(|| find(&range)).or_else(|| find("default"))
}

fn add_to_response(
    spec: &mut Document,
    response: &Response,
    content_type: &str,
    name: &str,
    entry: Value,
) -> Result<Pointer, ExampleError> {
    let described = described_content(response, content_type);
    let Some(media) = described else {
        let media = response.pointer.child("content").child(content_type);
        return add_named(spec, &media, Map::new(), name, entry);
    };
    let written = spec.get(&media.pointer).and_then(Value::as_object).cloned();
    add_named(spec, &media.pointer, written.unwrap_or_default(), name, entry)
}

fn described_content<'a>(response: &'a Response, content_type: &str) -> Option<&'a MediaType> {
    let main_type = content_type.split('/').next().unwrap_or_default();
    let wanted = [content_type.to_owned(), format!("{main_type}/*"), "*/*".to_owned()];
    wanted.iter().find_map(|wanted| {
        let mut content = response.content.iter();
        content.find(|media| essence(&media.name) == *wanted)
    })
}

fn add_named(
    spec: &mut Document,
    media: &Pointer,
    mut written: Map<String, Value>,
    name: &str,
    entry: Value,
) -> Result<Pointer, ExampleError> {
    let pointer = media.child("examples").child(name);
    let mut examples = match written.get("examples") {
        None | Some(Value::Null) => Map::new(),
        Some(Value::Object(examples)) => examples.clone(),
        Some(_) => return Err(ExampleError::UnreadableExamples),
    };
    if examples.contains_key(name) {
        return Err(ExampleError::NameTaken(name.to_owned()));
    }
    let Some(single) = written.shift_remove("example") else {
        spec.set(&pointer, entry)?;
        return Ok(pointer);
    };
    let earlier = unused_name(&examples);
    if name == earlier {
        return Err(ExampleError::NameTaken(name.to_owned()));
    }
    examples.insert(earlier, json!({ "value": single }));
    examples.insert(name.to_owned(), entry);
    written.insert("examples".to_owned(), Value::Object(examples));
    spec.set(media, Value::Object(written))?;
    Ok(pointer)
}

fn unused_name(examples: &Map<String, Value>) -> String {
    let mut name = EARLIER_EXAMPLE.to_owned();
    let mut number = 1;
    while examples.contains_key(&name) {
        number += 1;
        name = format!("{EARLIER_EXAMPLE} {number}");
    }
    name
}

fn add_response(
    spec: &mut Document,
    operation: &Operation,
    answer: &Answer,
    content_type: &str,
    name: &str,
    entry: Value,
) -> Result<Pointer, ExampleError> {
    let status = answer.response.status.to_string();
    let description = match answer.response.reason.as_str() {
        "" => format!("Status {status}"),
        reason => reason.to_owned(),
    };
    let response = operation.pointer.child("responses").child(&status);
    let value = json!({
        "description": description,
        "content": { content_type: { "examples": { name: entry } } },
    });
    spec.set(&response, value)?;
    let media = response.child("content").child(content_type);
    Ok(media.child("examples").child(name))
}

#[cfg(test)]
#[path = "../../tests/response/example.rs"]
mod tests;
