use std::fmt;

use serde_json::Value;

use super::{OperationPlace, SecurityRequirement, entries, flag, items, security, tag_names, text_field};
use crate::{Document, Pointer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
    Trace,
}

impl Method {
    pub const ALL: [Self; 8] = [
        Self::Get,
        Self::Post,
        Self::Put,
        Self::Patch,
        Self::Delete,
        Self::Head,
        Self::Options,
        Self::Trace,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Get => "get",
            Self::Post => "post",
            Self::Put => "put",
            Self::Patch => "patch",
            Self::Delete => "delete",
            Self::Head => "head",
            Self::Options => "options",
            Self::Trace => "trace",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.key() == key)
    }
}

impl fmt::Display for Method {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.key().to_ascii_uppercase())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Operation {
    pub pointer: Pointer,
    pub method: Method,
    pub path: String,
    pub operation_id: Option<String>,
    pub summary: Option<String>,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub deprecated: bool,
    pub parameters: Vec<Parameter>,
    pub request_body: Option<RequestBody>,
    pub responses: Vec<Response>,
    pub security: Vec<Vec<SecurityRequirement>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParameterLocation {
    Path,
    Query,
    Header,
    Cookie,
}

impl ParameterLocation {
    pub fn key(self) -> &'static str {
        match self {
            Self::Path => "path",
            Self::Query => "query",
            Self::Header => "header",
            Self::Cookie => "cookie",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        [Self::Path, Self::Query, Self::Header, Self::Cookie]
            .into_iter()
            .find(|location| location.key() == key)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Parameter {
    pub pointer: Pointer,
    pub name: String,
    pub location: ParameterLocation,
    pub required: bool,
    pub description: Option<String>,
    pub schema: Value,
    pub example: Option<Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RequestBody {
    pub pointer: Pointer,
    pub required: bool,
    pub content: Vec<MediaType>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MediaType {
    pub pointer: Pointer,
    pub name: String,
    pub schema: Option<Value>,
    pub examples: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Response {
    pub pointer: Pointer,
    pub status: String,
    pub description: String,
    pub content: Vec<MediaType>,
}

impl Document {
    pub fn operations(&self) -> Vec<Operation> {
        let places = self.operation_places();
        places.iter().map(|place| self.read_operation(place)).collect()
    }

    pub fn operation(&self, at: &Pointer) -> Option<Operation> {
        let places = self.operation_places();
        let place = places.iter().find(|place| place.pointer == *at)?;
        Some(self.read_operation(place))
    }

    fn read_operation(&self, place: &OperationPlace) -> Operation {
        let OperationPlace { pointer, value, .. } = place;
        let security = value.get("security").or_else(|| self.value().get("security"));
        Operation {
            pointer: pointer.clone(),
            method: place.method,
            path: place.path.to_owned(),
            operation_id: text_field(value, "operationId"),
            summary: text_field(value, "summary"),
            description: text_field(value, "description"),
            tags: tag_names(value),
            deprecated: flag(value, "deprecated"),
            parameters: self.operation_parameters(place),
            request_body: self.request_body(&pointer.child("requestBody")),
            responses: self.responses(&pointer.child("responses")),
            security: security::requirements(security),
        }
    }

    pub(crate) fn operation_parameters(&self, place: &OperationPlace) -> Vec<Parameter> {
        let mut parameters = self.parameters(&place.path_item.child("parameters"));
        for parameter in self.parameters(&place.pointer.child("parameters")) {
            let is_same = |other: &&mut Parameter| other.name == parameter.name && other.location == parameter.location;
            match parameters.iter_mut().find(is_same) {
                Some(shared) => *shared = parameter,
                None => parameters.push(parameter),
            }
        }
        parameters
    }

    fn parameters(&self, list: &Pointer) -> Vec<Parameter> {
        let count = items(self.get(list)).len();
        (0..count)
            .filter_map(|index| self.parameter(&list.child(index)))
            .collect()
    }

    fn parameter(&self, at: &Pointer) -> Option<Parameter> {
        let (pointer, value) = self.resolve(at)?;
        let location = ParameterLocation::from_key(value.get("in")?.as_str()?)?;
        let content = entries(value.get("content")).next().map(|(_, media_type)| media_type);
        let schema = value
            .get("schema")
            .or_else(|| content.and_then(|media_type| media_type.get("schema")));
        let examples = self.examples(&pointer, value);
        Some(Parameter {
            name: text_field(value, "name")?,
            location,
            required: flag(value, "required") || location == ParameterLocation::Path,
            description: text_field(value, "description"),
            schema: schema.cloned().unwrap_or_else(|| Value::Object(Default::default())),
            example: examples
                .into_iter()
                .next()
                .map(|(_, example)| example)
                .or_else(|| schema.and_then(|schema| schema.get("example")).cloned()),
            pointer,
        })
    }

    fn request_body(&self, at: &Pointer) -> Option<RequestBody> {
        let (pointer, value) = self.resolve(at)?;
        Some(RequestBody {
            required: flag(value, "required"),
            content: self.content(&pointer, value),
            pointer,
        })
    }

    fn responses(&self, at: &Pointer) -> Vec<Response> {
        entries(self.get(at))
            .filter(|(status, _)| !status.starts_with("x-"))
            .map(|(status, _)| {
                let written_at = at.child(status);
                let (pointer, value) = self.resolve(&written_at).unwrap_or((written_at, &Value::Null));
                Response {
                    status: status.clone(),
                    description: text_field(value, "description").unwrap_or_default(),
                    content: self.content(&pointer, value),
                    pointer,
                }
            })
            .collect()
    }

    fn content(&self, owner: &Pointer, value: &Value) -> Vec<MediaType> {
        let content = owner.child("content");
        entries(value.get("content"))
            .map(|(name, media_type)| {
                let pointer = content.child(name);
                MediaType {
                    name: name.clone(),
                    schema: media_type.get("schema").cloned(),
                    examples: self.examples(&pointer, media_type),
                    pointer,
                }
            })
            .collect()
    }

    fn examples(&self, owner: &Pointer, value: &Value) -> Vec<(String, Value)> {
        let single = value
            .get("example")
            .map(|example| ("example".to_owned(), example.clone()));
        let list = owner.child("examples");
        let named = entries(value.get("examples")).filter_map(|(name, _)| {
            let (_, example) = self.resolve(&list.child(name))?;
            Some((name.clone(), example.get("value")?.clone()))
        });
        single.into_iter().chain(named).collect()
    }
}
