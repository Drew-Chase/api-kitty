use serde_json::Value;

use super::{ParameterLocation, entries, items, text_field};
use crate::{Document, Method, Pointer};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SecurityRequirement {
    pub scheme: String,
    pub scopes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SecurityScheme {
    pub pointer: Pointer,
    pub name: String,
    pub kind: SecurityKind,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SecurityKind {
    ApiKey { location: ParameterLocation, name: String },
    Basic,
    Bearer { format: Option<String> },
    OAuth2,
    OpenIdConnect { url: String },
    Other(String),
}

impl Document {
    pub fn security_schemes(&self) -> Vec<SecurityScheme> {
        let schemes = Pointer::root().child("components").child("securitySchemes");
        entries(self.get(&schemes))
            .filter_map(|(name, _)| {
                let (pointer, scheme) = self.resolve(&schemes.child(name))?;
                Some(SecurityScheme {
                    pointer,
                    name: name.clone(),
                    kind: kind(scheme),
                    description: text_field(scheme, "description"),
                })
            })
            .collect()
    }
}

fn kind(scheme: &Value) -> SecurityKind {
    let field = |name| text_field(scheme, name).unwrap_or_default();
    match field("type").as_str() {
        "apiKey" => match ParameterLocation::from_key(&field("in")) {
            Some(location) => SecurityKind::ApiKey {
                location,
                name: field("name"),
            },
            None => SecurityKind::Other("apiKey".to_owned()),
        },
        "http" => match field("scheme").to_ascii_lowercase().as_str() {
            "basic" => SecurityKind::Basic,
            "bearer" => SecurityKind::Bearer {
                format: text_field(scheme, "bearerFormat"),
            },
            other => SecurityKind::Other(other.to_owned()),
        },
        "oauth2" => SecurityKind::OAuth2,
        "openIdConnect" => SecurityKind::OpenIdConnect {
            url: field("openIdConnectUrl"),
        },
        other => SecurityKind::Other(other.to_owned()),
    }
}

pub(super) fn requirements(list: Option<&Value>) -> Vec<Vec<SecurityRequirement>> {
    items(list)
        .iter()
        .map(|alternative| {
            entries(Some(alternative))
                .map(|(scheme, scopes)| SecurityRequirement {
                    scheme: scheme.clone(),
                    scopes: items(Some(scopes))
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect(),
                })
                .collect()
        })
        .collect()
}

pub(crate) fn security_requirement_lists(root: &Value) -> Vec<(Pointer, &[Value])> {
    let path_items = ["/paths", "/webhooks", "/components/pathItems"]
        .into_iter()
        .flat_map(|group| {
            let group_at = Pointer::parse(group).unwrap_or_default();
            entries(root.pointer(group)).map(move |(name, item)| (group_at.child(name), item))
        });
    let operations = path_items.flat_map(|(at, item)| {
        entries(Some(item))
            .filter(|(key, _)| Method::from_key(key).is_some())
            .map(move |(key, operation)| (at.child(key), operation))
    });
    std::iter::once((Pointer::root(), root))
        .chain(operations)
        .map(|(at, owner)| (at.child("security"), items(owner.get("security"))))
        .filter(|(_, requirements)| !requirements.is_empty())
        .collect()
}
