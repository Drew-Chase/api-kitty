mod operation;
mod schema;
mod security;
mod server;

pub use operation::{MediaType, Method, Operation, Parameter, ParameterLocation, RequestBody, Response};
pub use schema::NamedSchema;
pub(crate) use security::security_requirement_lists;
pub use security::{SecurityKind, SecurityRequirement, SecurityScheme};
pub use server::{Server, ServerVariable};

use serde_json::{Map, Value};

use crate::{Document, Pointer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OpenApiVersion {
    V3_0,
    V3_1,
}

impl OpenApiVersion {
    pub(crate) fn of(root: &Value) -> Option<Self> {
        let written = match root.get("openapi")? {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        let mut parts = written.split('.');
        match (parts.next()?, parts.next()?) {
            ("3", "0") => Some(Self::V3_0),
            ("3", "1") => Some(Self::V3_1),
            _ => None,
        }
    }
}

pub(crate) fn text_field(value: &Value, name: &str) -> Option<String> {
    value.get(name)?.as_str().map(str::to_owned)
}

pub(crate) fn flag(value: &Value, name: &str) -> bool {
    value.get(name).and_then(Value::as_bool).unwrap_or_default()
}

pub(crate) fn entries(value: Option<&Value>) -> impl Iterator<Item = (&String, &Value)> {
    value.and_then(Value::as_object).into_iter().flat_map(Map::iter)
}

pub(crate) fn items(value: Option<&Value>) -> &[Value] {
    value.and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub(crate) fn text_of(value: &Value) -> String {
    value.as_str().map_or_else(|| value.to_string(), str::to_owned)
}

pub(crate) struct OperationPlace<'a> {
    pub path: &'a str,
    pub method: Method,
    pub path_item: Pointer,
    pub pointer: Pointer,
    pub value: &'a Value,
}

impl Document {
    pub(crate) fn operation_places(&self) -> Vec<OperationPlace<'_>> {
        let paths = Pointer::root().child("paths");
        entries(self.value().get("paths"))
            .filter_map(|(path, _)| Some((path, self.resolve(&paths.child(path))?)))
            .flat_map(|(path, (path_item, value))| {
                entries(Some(value)).filter_map(move |(key, value)| {
                    let method = Method::from_key(key)?;
                    value.is_object().then(|| OperationPlace {
                        path,
                        method,
                        pointer: path_item.child(key),
                        path_item: path_item.clone(),
                        value,
                    })
                })
            })
            .collect()
    }

    pub fn tags(&self) -> Vec<String> {
        let declared = items(self.value().get("tags"))
            .iter()
            .filter_map(|tag| text_field(tag, "name"));
        let used = self
            .operation_places()
            .into_iter()
            .flat_map(|place| tag_names(place.value));
        let mut tags = Vec::new();
        for tag in declared.chain(used) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        tags
    }
}

pub(crate) fn tag_names(operation: &Value) -> Vec<String> {
    let tags = items(operation.get("tags")).iter();
    tags.filter_map(Value::as_str).map(str::to_owned).collect()
}

#[cfg(test)]
#[path = "../../tests/model/mod.rs"]
mod tests;
