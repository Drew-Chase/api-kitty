use std::path::PathBuf;
use std::sync::Arc;

use kitten_http::{Auth, HttpError, HttpRequest, Part, PartValue, RequestBody, RequestOptions, fill_path};
use kitten_spec::{Document, Operation, Parameter, ParameterLocation};
use thiserror::Error;

use super::body::BodyKind;
use super::parameters::{query_pairs, simple_value};
use super::{BodyDraft, FieldDraft, FormFieldDraft, FormValue, ParameterDraft, RequestDraft};
use crate::state::Snapshot;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BuildError {
    #[error("There is no server to send to. Add one to the spec or enter a custom address.")]
    NoServer,
    #[error("The server address \"{0}\" has no host. Enter a custom address that starts with http:// or https://.")]
    RelativeServer(String),
    #[error("Choose a file for the request body, then send again.")]
    NoBodyFile,
    #[error("Choose a file for the field \"{0}\", then send again.")]
    NoFieldFile(String),
    #[error(transparent)]
    Http(#[from] HttpError),
}

pub(crate) struct RequestPlan {
    pub snapshot: Arc<Snapshot>,
    pub operation: Operation,
    pub draft: RequestDraft,
    pub address: Option<String>,
    pub auth: Vec<Auth>,
    pub options: RequestOptions,
}

#[derive(Default)]
struct Placed {
    path: Vec<(String, String)>,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    cookies: Vec<String>,
}

impl RequestPlan {
    pub fn build(&self) -> Result<HttpRequest, BuildError> {
        let address = self.address.as_deref().ok_or(BuildError::NoServer)?;
        if !address.contains("://") {
            return Err(BuildError::RelativeServer(address.to_owned()));
        }
        let placed = place_parameters(&self.snapshot.document, &self.operation, &self.draft);
        let path = fill_path(&self.operation.path, &placed.path)?;
        let url = format!("{}{path}", address.trim_end_matches('/'));
        let mut request = HttpRequest::new(self.operation.method.to_string(), url);
        request.query = placed.query;
        request.headers = placed.headers;
        if !placed.cookies.is_empty() {
            request.headers.push(("Cookie".to_owned(), placed.cookies.join("; ")));
        }
        request.headers.extend(enabled_pairs(&self.draft.headers));
        request.body = request_body(&self.draft.body)?;
        request.auth = self.auth.clone();
        request.options = self.options.clone();
        Ok(request)
    }
}

pub(super) fn shown_path(spec: &Document, operation: &Operation, draft: &RequestDraft) -> String {
    let placed = place_parameters(spec, operation, draft);
    let path = fill_path(&operation.path, &placed.path).unwrap_or_else(|_| operation.path.clone());
    if placed.query.is_empty() {
        return path;
    }
    let mut query = url::form_urlencoded::Serializer::new(String::new());
    format!("{path}?{}", query.extend_pairs(&placed.query).finish())
}

fn place_parameters(spec: &Document, operation: &Operation, draft: &RequestDraft) -> Placed {
    let mut placed = Placed::default();
    let enabled = draft.parameters.iter().filter(|parameter| parameter.enabled);
    for value in enabled {
        if let Some(parameter) = described(operation, value) {
            place(spec, parameter, &value.value, &mut placed);
        }
    }
    placed.query.extend(enabled_pairs(&draft.extra_query));
    placed
}

fn described<'a>(operation: &'a Operation, value: &ParameterDraft) -> Option<&'a Parameter> {
    let mut parameters = operation.parameters.iter();
    parameters.find(|parameter| parameter.name == value.name && parameter.location == value.location)
}

fn place(spec: &Document, parameter: &Parameter, value: &str, placed: &mut Placed) {
    let name = parameter.name.clone();
    match parameter.location {
        ParameterLocation::Path => placed.path.push((name, simple_value(spec, parameter, value))),
        ParameterLocation::Header => placed.headers.push((name, simple_value(spec, parameter, value))),
        ParameterLocation::Query => placed.query.extend(query_pairs(spec, parameter, value)),
        ParameterLocation::Cookie => {
            let pairs = query_pairs(spec, parameter, value).into_iter();
            placed
                .cookies
                .extend(pairs.map(|(name, value)| format!("{name}={value}")));
        }
    }
}

fn enabled_pairs(fields: &[FieldDraft]) -> impl Iterator<Item = (String, String)> {
    let enabled = fields.iter().filter(|field| field.enabled && !field.name.is_empty());
    enabled.map(|field| (field.name.clone(), field.value.clone()))
}

fn request_body(body: &BodyDraft) -> Result<RequestBody, BuildError> {
    let Some(content_type) = body.content_type.clone() else {
        return Ok(RequestBody::Empty);
    };
    let fields = body
        .fields
        .iter()
        .filter(|field| field.enabled && !field.name.is_empty());
    match BodyKind::of(&content_type) {
        BodyKind::Text if body.text.is_empty() => Ok(RequestBody::Empty),
        BodyKind::Text => Ok(RequestBody::Text {
            content_type,
            text: body.text.clone(),
        }),
        BodyKind::UrlEncoded => Ok(RequestBody::Form(fields.map(form_pair).collect())),
        BodyKind::Multipart => fields.map(part).collect::<Result<_, _>>().map(RequestBody::Multipart),
        BodyKind::File => match chosen_file(body.file.as_ref()) {
            Some(path) => Ok(RequestBody::File { content_type, path }),
            None => Err(BuildError::NoBodyFile),
        },
    }
}

fn form_pair(field: &FormFieldDraft) -> (String, String) {
    let value = match &field.value {
        FormValue::Text(text) => text.clone(),
        FormValue::File(path) => path.display().to_string(),
    };
    (field.name.clone(), value)
}

fn part(field: &FormFieldDraft) -> Result<Part, BuildError> {
    let value = match &field.value {
        FormValue::Text(text) => PartValue::Text(text.clone()),
        FormValue::File(path) => {
            let path = chosen_file(Some(path)).ok_or_else(|| BuildError::NoFieldFile(field.name.clone()))?;
            PartValue::File(path)
        }
    };
    Ok(Part {
        name: field.name.clone(),
        value,
    })
}

fn chosen_file(path: Option<&PathBuf>) -> Option<PathBuf> {
    path.filter(|path| !path.as_os_str().is_empty()).cloned()
}

#[cfg(test)]
#[path = "../../tests/request/build.rs"]
mod tests;
