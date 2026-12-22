use std::path::PathBuf;

use kitten_contract::{Dialect, request_example};
use kitten_spec::{Document, MediaType, Operation};
use serde_json::Value;

use super::parameters::value_text;
use super::{BodyDraft, FormFieldDraft, FormValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    Text,
    UrlEncoded,
    Multipart,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodySource {
    Schema,
    Example(String),
}

impl BodyKind {
    pub fn of(content_type: &str) -> Self {
        let essence = essence(content_type);
        match essence.as_str() {
            "application/x-www-form-urlencoded" => Self::UrlEncoded,
            "multipart/form-data" => Self::Multipart,
            _ if is_json(&essence) || is_text(&essence) => Self::Text,
            _ => Self::File,
        }
    }
}

pub(crate) fn essence(content_type: &str) -> String {
    let bare = content_type.split(';').next().unwrap_or_default();
    bare.trim().to_ascii_lowercase()
}

pub(crate) fn is_json(essence: &str) -> bool {
    essence.ends_with("/json") || essence.ends_with("+json")
}

fn is_text(essence: &str) -> bool {
    const TEXT_TYPES: [&str; 6] = [
        "application/xml",
        "application/yaml",
        "application/x-yaml",
        "application/javascript",
        "application/graphql",
        "application/x-ndjson",
    ];
    essence.starts_with("text/") || essence.ends_with("+xml") || TEXT_TYPES.contains(&essence)
}

pub(crate) fn dialect(spec: &Document) -> Dialect {
    match spec.version() {
        Some(kitten_spec::OpenApiVersion::V3_0) => Dialect::OpenApi3_0,
        _ => Dialect::OpenApi3_1,
    }
}

pub(super) fn preferred_content_type(operation: &Operation) -> Option<String> {
    let content = &operation.request_body.as_ref()?.content;
    let json = content.iter().find(|media| is_json(&essence(&media.name)));
    json.or(content.first()).map(|media| media.name.clone())
}

pub(super) fn default_source(operation: &Operation, content_type: &str) -> BodySource {
    media_type(operation, content_type)
        .and_then(|media| media.examples.first())
        .map_or(BodySource::Schema, |(name, _)| BodySource::Example(name.clone()))
}

pub(crate) fn fill_body(spec: &Document, operation: &Operation, content_type: &str, source: &BodySource) -> BodyDraft {
    let mut body = BodyDraft {
        content_type: Some(content_type.to_owned()),
        ..BodyDraft::default()
    };
    let Some(media) = media_type(operation, content_type) else {
        return body;
    };
    let value = body_value(spec, media, source);
    match BodyKind::of(content_type) {
        BodyKind::Text => body.text = text_of(&value, content_type),
        BodyKind::UrlEncoded | BodyKind::Multipart => body.fields = form_fields(spec, media, &value),
        BodyKind::File => {}
    }
    body
}

fn media_type<'a>(operation: &'a Operation, content_type: &str) -> Option<&'a MediaType> {
    let content = &operation.request_body.as_ref()?.content;
    content.iter().find(|media| media.name == content_type)
}

fn body_value(spec: &Document, media: &MediaType, source: &BodySource) -> Value {
    let example = match source {
        BodySource::Example(wanted) => media.examples.iter().find(|(name, _)| name == wanted),
        BodySource::Schema => None,
    };
    match (example, &media.schema) {
        (Some((_, value)), _) => value.clone(),
        (None, Some(schema)) => request_example(spec.value(), schema, dialect(spec)),
        (None, None) => Value::Null,
    }
}

fn text_of(value: &Value, content_type: &str) -> String {
    match value {
        Value::Null => String::new(),
        value if is_json(&essence(content_type)) => serde_json::to_string_pretty(value).unwrap_or_default(),
        Value::String(text) => text.clone(),
        _ => String::new(),
    }
}

fn form_fields(spec: &Document, media: &MediaType, value: &Value) -> Vec<FormFieldDraft> {
    let entries = value.as_object().into_iter().flatten();
    entries
        .map(|(name, value)| FormFieldDraft {
            name: name.clone(),
            value: if holds_file(spec, media, name) {
                FormValue::File(PathBuf::new())
            } else {
                FormValue::Text(value_text(value))
            },
            enabled: true,
        })
        .collect()
}

fn holds_file(spec: &Document, media: &MediaType, property: &str) -> bool {
    let schema = media.pointer.child("schema");
    let Some((schema, _)) = spec.resolve(&schema) else {
        return false;
    };
    let property = schema.child("properties").child(property);
    spec.resolve(&property).is_some_and(|(_, schema)| {
        let is_binary = schema.get("format").and_then(Value::as_str) == Some("binary");
        is_binary || schema.get("contentMediaType").is_some()
    })
}

#[cfg(test)]
#[path = "../../tests/request/body.rs"]
mod tests;
