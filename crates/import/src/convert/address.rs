use serde_json::{Map, Value, json};

use super::{
    secrets::{Secrets, split_credentials},
    variables::{Lookup, Piece, Scope, pieces},
};
use crate::collection::{Environment, Variable};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Server {
    pub url: String,
    pub names: Vec<String>,
    pub variables: Vec<(String, String)>,
}

impl Server {
    pub fn to_value(&self) -> Value {
        let mut server = Map::new();
        server.insert("url".into(), json!(self.url));
        if !self.names.is_empty() {
            server.insert("description".into(), json!(self.names.join(", ")));
        }
        if !self.variables.is_empty() {
            let variables = self.variables.iter();
            let variables: Map<String, Value> = variables
                .map(|(name, default)| (name.clone(), json!({ "default": default })))
                .collect();
            server.insert("variables".into(), Value::Object(variables));
        }
        Value::Object(server)
    }
}

pub(crate) struct Target {
    pub servers: Vec<Server>,
    pub path: String,
    pub query: String,
}

pub(crate) fn split(raw: &str, scope: &Scope, environments: &[Environment], secrets: &Secrets) -> Target {
    let raw = raw.trim();
    let raw = &without_credentials(raw);
    let raw = &opened(raw, scope, environments);
    let bare = raw.split('#').next().unwrap_or_default();
    let (location, query) = bare.split_once('?').unwrap_or((bare, ""));
    let (address, path) = location.split_at(address_end(location));
    Target {
        servers: servers(address, scope, environments, secrets),
        path: path.to_owned(),
        query: query.to_owned(),
    }
}

fn without_credentials(url: &str) -> String {
    match split_credentials(url) {
        Some((start, credentials)) => [&url[..start], &url[start + credentials.len() + 1..]].concat(),
        None => url.to_owned(),
    }
}

fn opened(raw: &str, scope: &Scope, environments: &[Environment]) -> String {
    let holds_whole_url = matches!(pieces(raw).as_slice(), [Piece::Variable(_)]);
    if !holds_whole_url {
        return raw.to_owned();
    }
    let in_environments = environments
        .iter()
        .map(|environment| scope.with(&environment.variables));
    let resolved = std::iter::once(scope.clone())
        .chain(in_environments)
        .find_map(|scope| known(scope.resolve(raw)));
    match resolved {
        Some(url) if url[address_end(&url)..].trim_matches('/').is_empty() => raw.to_owned(),
        Some(url) => without_credentials(&url),
        None => raw.to_owned(),
    }
}

fn known(value: Lookup) -> Option<String> {
    match value {
        Lookup::Known(value) => Some(value),
        Lookup::Secret | Lookup::Missing => None,
    }
}

fn address_end(location: &str) -> usize {
    let after_scheme = location.find("://").map_or(0, |at| at + 3);
    let mut at = 0;
    for piece in pieces(location) {
        let length = match piece {
            Piece::Text(text) => {
                let skipped = after_scheme.saturating_sub(at).min(text.len());
                if let Some(slash) = text[skipped..].find('/') {
                    return at + skipped + slash;
                }
                text.len()
            }
            Piece::Variable(name) => variable_length(&location[at..], name),
        };
        at += length;
    }
    location.len()
}

fn variable_length(text: &str, name: &str) -> usize {
    text.find("}}").map_or(name.len(), |end| end + 2)
}

fn servers(address: &str, scope: &Scope, environments: &[Environment], secrets: &Secrets) -> Vec<Server> {
    if address.is_empty() {
        return Vec::new();
    }
    let mut found: Vec<Server> = Vec::new();
    let mut add = |server: Server| match found.iter_mut().find(|known| known.url == server.url) {
        Some(known) => {
            for name in server.names {
                if !known.names.contains(&name) {
                    known.names.push(name);
                }
            }
        }
        None => found.push(server),
    };
    for environment in environments {
        let scope = scope.with(&environment.variables);
        add(server(address, &scope, Some(&environment.name), secrets));
    }
    let usual = server(address, scope, None, secrets);
    if environments.is_empty() || usual.variables.is_empty() {
        add(usual);
    }
    for alternative in alternatives(address, scope) {
        add(server(address, &scope.with(&alternative), None, secrets));
    }
    if found.iter().any(|server| server.variables.is_empty()) {
        found.retain(|server| server.variables.is_empty());
    }
    found
}

fn alternatives(address: &str, scope: &Scope) -> Vec<Vec<Variable>> {
    const MOST: usize = 20;
    let names = pieces(address).into_iter().filter_map(|piece| match piece {
        Piece::Variable(name) => Some(name),
        Piece::Text(_) => None,
    });
    let swapped = names.flat_map(|name| {
        let values = scope.disabled_values(name).into_iter();
        values.map(move |value| vec![Variable::new(name, value)])
    });
    swapped.take(MOST).collect()
}

fn server(address: &str, scope: &Scope, environment: Option<&str>, secrets: &Secrets) -> Server {
    let mut url = String::new();
    let mut variables: Vec<(String, String)> = Vec::new();
    for piece in pieces(address) {
        match piece {
            Piece::Text(text) => url.push_str(&text.replace('{', "%7B").replace('}', "%7D")),
            Piece::Variable(name) => match scope.find(name) {
                Lookup::Known(value) if !secrets.holds(&value) => url.push_str(&value),
                _ => {
                    let default = if url.is_empty() {
                        "http://localhost"
                    } else {
                        "localhost"
                    };
                    let name = variable_name(name);
                    url.push_str(&format!("{{{name}}}"));
                    if !variables.iter().any(|(known, _)| *known == name) {
                        variables.push((name, default.to_owned()));
                    }
                }
            },
        }
    }
    let url = without_credentials(&url);
    let url = url.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let has_scheme = url.contains("://") || url.starts_with('{');
    let url = if has_scheme {
        url.to_owned()
    } else {
        format!("http://{url}")
    };
    Server {
        url: secrets.clean_name(&url),
        names: environment.map(|name| secrets.clean_name(name)).into_iter().collect(),
        variables,
    }
}

fn variable_name(name: &str) -> String {
    let kept = |character: char| character.is_alphanumeric() || matches!(character, '_' | '-' | '.');
    name.chars()
        .map(|character| if kept(character) { character } else { '_' })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/convert/address.rs"]
mod tests;
