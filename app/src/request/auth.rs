use std::collections::HashMap;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use kitten_http::{Auth, Secret};
use kitten_spec::{Operation, ParameterLocation, SecurityKind, SecurityScheme};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CredentialField {
    Token,
    Username,
    Password,
    Key,
}

impl CredentialField {
    pub fn key(self) -> &'static str {
        match self {
            Self::Token => "token",
            Self::Username => "username",
            Self::Password => "password",
            Self::Key => "key",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CredentialSlot {
    pub scheme: String,
    pub server: String,
    pub field: CredentialField,
}

pub fn credential_fields(kind: &SecurityKind) -> &'static [CredentialField] {
    match kind {
        SecurityKind::ApiKey { .. } => &[CredentialField::Key],
        SecurityKind::Basic => &[CredentialField::Username, CredentialField::Password],
        SecurityKind::Bearer { .. } | SecurityKind::OAuth2 | SecurityKind::OpenIdConnect { .. } => {
            &[CredentialField::Token]
        }
        SecurityKind::Other(_) => &[],
    }
}

pub fn credential_slots(scheme: &SecurityScheme, server: &str) -> Vec<CredentialSlot> {
    let fields = credential_fields(&scheme.kind).iter();
    fields.map(|field| slot(scheme, server, *field)).collect()
}

fn slot(scheme: &SecurityScheme, server: &str, field: CredentialField) -> CredentialSlot {
    CredentialSlot {
        scheme: scheme.name.clone(),
        server: server.to_owned(),
        field,
    }
}

pub(crate) fn required_schemes<'a>(
    operation: &Operation,
    schemes: &'a [SecurityScheme],
    choice: usize,
) -> Vec<&'a SecurityScheme> {
    let alternative = operation.security.get(choice).or(operation.security.first());
    let required = alternative.into_iter().flatten();
    required
        .filter_map(|requirement| schemes.iter().find(|scheme| scheme.name == requirement.scheme))
        .collect()
}

pub(crate) fn auth_entries(
    schemes: &[&SecurityScheme],
    server: &str,
    secrets: &HashMap<CredentialSlot, Secret>,
) -> Vec<Auth> {
    schemes
        .iter()
        .filter_map(|scheme| {
            let secret = |field| {
                let found = secrets.get(&slot(scheme, server, field));
                found.filter(|secret| !secret.is_empty()).cloned()
            };
            auth_entry(&scheme.kind, secret)
        })
        .collect()
}

pub(crate) fn secret_values(credentials: &HashMap<CredentialSlot, Secret>) -> Vec<Secret> {
    let filled = credentials.iter().filter(|(_, secret)| !secret.is_empty());
    filled
        .flat_map(|(slot, secret)| {
            let partner = |field| {
                let slot = CredentialSlot { field, ..slot.clone() };
                credentials.get(&slot).cloned().unwrap_or_default()
            };
            match slot.field {
                CredentialField::Token | CredentialField::Key => vec![secret.clone()],
                CredentialField::Password => {
                    let login = encoded_login(&partner(CredentialField::Username), secret);
                    vec![secret.clone(), login]
                }
                CredentialField::Username if partner(CredentialField::Password).is_empty() => {
                    vec![secret.clone(), encoded_login(secret, &Secret::default())]
                }
                CredentialField::Username => Vec::new(),
            }
        })
        .collect()
}

pub(super) fn encoded_login(username: &Secret, password: &Secret) -> Secret {
    Secret::new(STANDARD.encode(format!("{}:{}", username.expose(), password.expose())))
}

fn auth_entry(kind: &SecurityKind, secret: impl Fn(CredentialField) -> Option<Secret>) -> Option<Auth> {
    match kind {
        SecurityKind::ApiKey { location, name } => api_key(*location, name.clone(), secret(CredentialField::Key)?),
        SecurityKind::Basic => basic(secret(CredentialField::Username), secret(CredentialField::Password)),
        SecurityKind::Bearer { .. } | SecurityKind::OAuth2 | SecurityKind::OpenIdConnect { .. } => {
            secret(CredentialField::Token).map(Auth::Bearer)
        }
        SecurityKind::Other(_) => None,
    }
}

fn api_key(location: ParameterLocation, name: String, value: Secret) -> Option<Auth> {
    match location {
        ParameterLocation::Header => Some(Auth::Header { name, value }),
        ParameterLocation::Query => Some(Auth::Query { name, value }),
        ParameterLocation::Cookie => Some(Auth::Cookie { name, value }),
        ParameterLocation::Path => None,
    }
}

fn basic(username: Option<Secret>, password: Option<Secret>) -> Option<Auth> {
    if username.is_none() && password.is_none() {
        return None;
    }
    Some(Auth::Basic {
        username: username.unwrap_or_default(),
        password: password.unwrap_or_default(),
    })
}

#[cfg(test)]
#[path = "../../tests/request/auth.rs"]
mod tests;
