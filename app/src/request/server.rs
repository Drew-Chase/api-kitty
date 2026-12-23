use std::collections::BTreeMap;

use kitten_spec::Server;
use serde::{Deserialize, Serialize};

use super::redact::{Redactor, is_sensitive_name, without_credentials, without_query_secrets};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerSelection {
    pub url: Option<String>,
    pub custom_url: Option<String>,
    pub uses_custom: bool,
    pub variables: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveServer {
    pub template: String,
    pub address: String,
    pub label: String,
    pub is_custom: bool,
}

impl ActiveServer {
    pub fn secret_scope(&self) -> String {
        server_scope(&self.address)
    }
}

pub(crate) fn server_scope(address: &str) -> String {
    let bare = without_credentials(address);
    let bare = bare.split(['?', '#']).next().unwrap_or_default();
    bare.trim_end_matches('/').to_owned()
}

impl ServerSelection {
    pub fn active(&self, servers: &[Server]) -> Option<ActiveServer> {
        if self.uses_custom
            && let Some(url) = &self.custom_url
        {
            return Some(ActiveServer {
                template: url.clone(),
                address: url.clone(),
                label: "Custom".to_owned(),
                is_custom: true,
            });
        }
        self.active_in_spec(servers).map(|server| self.describe(server))
    }

    pub fn active_in_spec<'a>(&self, servers: &'a [Server]) -> Option<&'a Server> {
        let chosen = servers.iter().find(|server| Some(&server.url) == self.url.as_ref());
        chosen.or(servers.first())
    }

    pub fn describe(&self, server: &Server) -> ActiveServer {
        ActiveServer {
            template: server.url.clone(),
            address: self.address_of(server),
            label: server.description.clone().unwrap_or_else(|| server.url.clone()),
            is_custom: false,
        }
    }

    pub fn variable(&self, server: &Server, name: &str) -> Option<String> {
        let variable = server.variables.iter().find(|variable| variable.name == name)?;
        let chosen = self
            .variables
            .get(&server.url)
            .and_then(|values| values.get(name))
            .filter(|value| variable.allowed.is_empty() || variable.allowed.contains(value));
        Some(chosen.unwrap_or(&variable.default).clone())
    }

    fn address_of(&self, server: &Server) -> String {
        let mut address = server.url.clone();
        for variable in &server.variables {
            let value = self.variable(server, &variable.name).unwrap_or_default();
            address = address.replace(&format!("{{{}}}", variable.name), &value);
        }
        address
    }

    pub(super) fn without_secrets(&self, redactor: &Redactor) -> Self {
        let clean_url = |url: &String| redactor.replace(&without_query_secrets(&without_credentials(url)), "");
        let variables = self.variables.iter().map(|(server, values)| {
            let kept = values.iter().filter(|(name, _)| !is_sensitive_name(name));
            let kept = kept.map(|(name, value)| (name.clone(), redactor.replace(value, "")));
            (server.clone(), kept.collect())
        });
        Self {
            url: self.url.clone(),
            custom_url: self.custom_url.as_ref().map(clean_url),
            uses_custom: self.uses_custom,
            variables: variables.collect(),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/request/server.rs"]
mod tests;
