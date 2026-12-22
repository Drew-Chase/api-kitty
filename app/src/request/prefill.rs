use kitten_contract::example;
use kitten_spec::{Document, Operation, Parameter};
use serde_json::Value;

use super::body::{default_source, dialect, fill_body, preferred_content_type};
use super::parameters::value_text;
use super::redact::is_sensitive_name;
use super::{BodyDraft, ParameterDraft, RequestDraft};

pub(crate) fn prefill(spec: &Document, operation: &Operation) -> RequestDraft {
    let parameters = operation.parameters.iter();
    RequestDraft {
        parameters: parameters.map(|parameter| parameter_draft(spec, parameter)).collect(),
        body: body_draft(spec, operation),
        ..RequestDraft::default()
    }
}

fn parameter_draft(spec: &Document, parameter: &Parameter) -> ParameterDraft {
    ParameterDraft {
        name: parameter.name.clone(),
        location: parameter.location,
        value: starting_value(spec, parameter),
        enabled: parameter.required,
        sensitive: is_sensitive(spec, parameter),
    }
}

fn starting_value(spec: &Document, parameter: &Parameter) -> String {
    let written = parameter.example.clone().or_else(|| default_of(spec, parameter));
    let value = match written {
        Some(value) => value,
        None if parameter.required => example(spec.value(), &parameter.schema, dialect(spec)),
        None => Value::Null,
    };
    value_text(&value)
}

fn default_of(spec: &Document, parameter: &Parameter) -> Option<Value> {
    resolved_schema(spec, parameter)?.get("default").cloned()
}

fn is_sensitive(spec: &Document, parameter: &Parameter) -> bool {
    let format = resolved_schema(spec, parameter).and_then(|schema| schema.get("format")?.as_str());
    format == Some("password") || is_sensitive_name(&parameter.name)
}

fn resolved_schema<'a>(spec: &'a Document, parameter: &Parameter) -> Option<&'a Value> {
    let schema = parameter.pointer.child("schema");
    spec.resolve(&schema).map(|(_, schema)| schema)
}

fn body_draft(spec: &Document, operation: &Operation) -> BodyDraft {
    let Some(content_type) = preferred_content_type(operation) else {
        return BodyDraft::default();
    };
    let source = default_source(operation, &content_type);
    fill_body(spec, operation, &content_type, &source)
}

#[cfg(test)]
#[path = "../../tests/request/prefill.rs"]
mod tests;
