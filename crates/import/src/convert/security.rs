use serde_json::{Map, Value, json};

use super::{
    secrets::Secrets,
    variables::{Lookup, Scope},
};
use crate::collection::{Auth, AuthKind, KeyPlace, OAuth2, OAuth2Flow};

#[derive(Default)]
pub(crate) struct Schemes {
    known: Vec<(String, Value)>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Requirement {
    Open,
    Scheme { name: String, scopes: Vec<String> },
}

impl Requirement {
    pub fn to_value(&self) -> Value {
        match self {
            Self::Open => json!({}),
            Self::Scheme { name, scopes } => {
                let mut requirement = Map::new();
                requirement.insert(name.clone(), json!(scopes));
                Value::Object(requirement)
            }
        }
    }
}

impl Schemes {
    pub fn require(
        &mut self,
        auth: &Auth,
        scope: &Scope,
        secrets: &Secrets,
        problems: &mut Vec<String>,
    ) -> Requirement {
        let mut scopes = Vec::new();
        let (usual_name, scheme) = match &auth.kind {
            AuthKind::Inherit | AuthKind::None => return Requirement::Open,
            AuthKind::Unsupported(kind) => {
                problems.push(format!("{kind} sign-in, which OpenAPI can't describe"));
                return Requirement::Open;
            }
            AuthKind::Basic => ("basicAuth", http("basic")),
            AuthKind::Bearer => ("bearerAuth", http("bearer")),
            AuthKind::Digest => ("digestAuth", http("digest")),
            AuthKind::ApiKey { name, place } => match scope.resolve(name) {
                Lookup::Known(name) if !name.is_empty() => ("apiKeyAuth", api_key(&secrets.clean_name(&name), *place)),
                _ => {
                    problems.push("API key sign-in without a name for the key".to_owned());
                    return Requirement::Open;
                }
            },
            AuthKind::OAuth2(settings) => match oauth2(settings, scope, secrets) {
                Some((scheme, wanted)) => {
                    scopes = wanted;
                    ("oauth2", scheme)
                }
                None => {
                    problems.push("The OAuth 2 addresses, so sign-in is described as a bearer token".to_owned());
                    ("bearerAuth", http("bearer"))
                }
            },
        };
        Requirement::Scheme {
            name: self.name_for(usual_name, scheme),
            scopes,
        }
    }

    fn name_for(&mut self, usual_name: &str, scheme: Value) -> String {
        if let Some((name, _)) = self.known.iter().find(|(_, known)| *known == scheme) {
            return name.clone();
        }
        let mut name = usual_name.to_owned();
        let mut number = 2;
        while self.known.iter().any(|(known, _)| *known == name) {
            name = format!("{usual_name}{number}");
            number += 1;
        }
        self.known.push((name.clone(), scheme));
        name
    }

    pub fn into_value(self) -> Option<Value> {
        (!self.known.is_empty()).then(|| Value::Object(self.known.into_iter().collect()))
    }
}

fn http(scheme: &str) -> Value {
    json!({ "type": "http", "scheme": scheme })
}

fn api_key(name: &str, place: KeyPlace) -> Value {
    let place = match place {
        KeyPlace::Header => "header",
        KeyPlace::Query => "query",
        KeyPlace::Cookie => "cookie",
    };
    json!({ "type": "apiKey", "name": name, "in": place })
}

fn oauth2(settings: &OAuth2, scope: &Scope, secrets: &Secrets) -> Option<(Value, Vec<String>)> {
    let address = |text: &str| match scope.resolve(text) {
        Lookup::Known(url) if url.contains("://") && !secrets.holds(&url) => Some(url),
        _ => None,
    };
    let wanted = match scope.resolve(&settings.scope) {
        Lookup::Known(text) => text
            .split([' ', ','])
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
        _ => Vec::new(),
    };
    let mut flow = Map::new();
    let needs_authorization = matches!(settings.flow, OAuth2Flow::AuthorizationCode | OAuth2Flow::Implicit);
    if needs_authorization {
        flow.insert("authorizationUrl".into(), json!(address(&settings.authorization_url)?));
    }
    if settings.flow != OAuth2Flow::Implicit {
        flow.insert("tokenUrl".into(), json!(address(&settings.token_url)?));
    }
    let scopes: Map<String, Value> = wanted.iter().map(|name: &String| (name.clone(), json!(""))).collect();
    flow.insert("scopes".into(), Value::Object(scopes));
    let name = match settings.flow {
        OAuth2Flow::AuthorizationCode => "authorizationCode",
        OAuth2Flow::ClientCredentials => "clientCredentials",
        OAuth2Flow::Password => "password",
        OAuth2Flow::Implicit => "implicit",
    };
    let mut flows = Map::new();
    flows.insert(name.into(), Value::Object(flow));
    Some((json!({ "type": "oauth2", "flows": flows }), wanted))
}

#[cfg(test)]
#[path = "../../tests/convert/security.rs"]
mod tests;
