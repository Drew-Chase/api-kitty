use std::fmt;
use std::str::FromStr;

use kitten_spec::{Document, Method, NamedSchema, OpenApiVersion, Operation, SecurityScheme, Server};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OperationKey {
    pub path: String,
    pub method: Method,
}

impl OperationKey {
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            method,
        }
    }

    pub fn of(operation: &Operation) -> Self {
        Self::new(operation.method, operation.path.clone())
    }
}

impl fmt::Display for OperationKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.method, self.path)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownOperation;

impl FromStr for OperationKey {
    type Err = UnknownOperation;

    fn from_str(text: &str) -> Result<Self, UnknownOperation> {
        let (method, path) = text.split_once(' ').ok_or(UnknownOperation)?;
        let method = Method::from_key(&method.to_ascii_lowercase()).ok_or(UnknownOperation)?;
        Ok(Self::new(method, path))
    }
}

pub struct Snapshot {
    pub document: Document,
    pub outline: Outline,
    pub revision: u64,
    pub is_dirty: bool,
}

impl Snapshot {
    pub(crate) fn new(document: Document, revision: u64) -> Self {
        Self {
            outline: Outline::of(&document),
            is_dirty: document.is_dirty(),
            document,
            revision,
        }
    }
}

pub struct Outline {
    pub name: Option<String>,
    pub title: String,
    pub version: Option<OpenApiVersion>,
    pub version_text: String,
    pub operations: Vec<Operation>,
    pub tags: Vec<String>,
    pub servers: Vec<Server>,
    pub schemas: Vec<NamedSchema>,
    pub security_schemes: Vec<SecurityScheme>,
}

impl Outline {
    fn of(document: &Document) -> Self {
        let text_at = |pointer: &str| {
            let written = document.value().pointer(pointer).and_then(Value::as_str);
            written.unwrap_or_default().to_owned()
        };
        Self {
            name: document.name(),
            title: text_at("/info/title"),
            version: document.version(),
            version_text: text_at("/openapi"),
            operations: document.operations(),
            tags: document.tags(),
            servers: document.servers(),
            schemas: document.schemas(),
            security_schemes: document.security_schemes(),
        }
    }

    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or_else(|| self.title.trim())
    }

    pub fn operation(&self, key: &OperationKey) -> Option<&Operation> {
        self.operations
            .iter()
            .find(|operation| operation.method == key.method && operation.path == key.path)
    }

    pub fn schema(&self, name: &str) -> Option<&NamedSchema> {
        self.schemas.iter().find(|schema| schema.name == name)
    }
}

#[cfg(test)]
#[path = "../../tests/state/snapshot.rs"]
mod tests;
