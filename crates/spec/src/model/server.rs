use serde_json::Value;

use super::{entries, items, text_field, text_of};
use crate::{Document, Pointer};

#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub pointer: Pointer,
    pub url: String,
    pub description: Option<String>,
    pub variables: Vec<ServerVariable>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ServerVariable {
    pub name: String,
    pub default: String,
    pub allowed: Vec<String>,
}

impl Document {
    pub fn servers(&self) -> Vec<Server> {
        let list = Pointer::root().child("servers");
        items(self.value().get("servers"))
            .iter()
            .enumerate()
            .filter_map(|(index, server)| {
                Some(Server {
                    pointer: list.child(index),
                    url: text_field(server, "url")?,
                    description: text_field(server, "description"),
                    variables: variables(server),
                })
            })
            .collect()
    }
}

fn variables(server: &Value) -> Vec<ServerVariable> {
    entries(server.get("variables"))
        .map(|(name, variable)| ServerVariable {
            name: name.clone(),
            default: variable.get("default").map(text_of).unwrap_or_default(),
            allowed: items(variable.get("enum")).iter().map(text_of).collect(),
        })
        .collect()
}
