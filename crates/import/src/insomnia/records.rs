use std::collections::{HashMap, HashSet};

use kitten_spec::{Format, parse_value};
use serde_json::Value;

use super::request::{environment, folder, request};
use crate::{
    Loaded,
    collection::{Collection, Item, Skipped},
    json::text,
    source::{Content, SpecSource},
};

const DEEPEST_GROUP: usize = 32;

#[derive(Default)]
pub(crate) struct Records {
    children: HashMap<String, Vec<Value>>,
    pub workspaces: Vec<Value>,
}

impl Records {
    pub fn new(records: impl IntoIterator<Item = Value>) -> Self {
        let mut read = Self::default();
        for record in records {
            if kind(&record) == "workspace" {
                read.workspaces.push(record);
            } else {
                read.children.entry(text(&record, "parentId")).or_default().push(record);
            }
        }
        for children in read.children.values_mut() {
            children.sort_by(|left, right| sort_key(left).total_cmp(&sort_key(right)));
        }
        read
    }

    fn children(&self, id: &str, wanted: &str) -> impl Iterator<Item = &Value> {
        let children = self.children.get(id).map_or(&[][..], Vec::as_slice);
        children.iter().filter(move |record| kind(record) == wanted)
    }

    pub fn requests_in(&self, id: &str) -> usize {
        self.count(id, &mut HashSet::new())
    }

    fn count<'a>(&'a self, id: &'a str, seen: &mut HashSet<&'a str>) -> usize {
        if seen.len() > 10_000 || !seen.insert(id) {
            return 0;
        }
        let own = self.children(id, "request").count();
        let groups: Vec<&str> = self.children(id, "request_group").filter_map(id_of).collect();
        own + groups.into_iter().map(|group| self.count(group, seen)).sum::<usize>()
    }

    pub fn spec_text(&self, workspace: &str) -> Option<String> {
        let contents = self.children(workspace, "api_spec").map(|spec| text(spec, "contents"));
        contents.into_iter().find(|contents| is_openapi(contents))
    }

    pub fn load(&self, workspace: &Value) -> Loaded {
        let id = text(workspace, "_id");
        let name = text(workspace, "name");
        if let Some(contents) = self.spec_text(&id) {
            return Loaded(Content::Spec {
                name,
                source: SpecSource::Text(contents),
                requests: self.requests_in(&id),
            });
        }
        let mut collection = Collection {
            name,
            description: super::request::description(workspace),
            auth: super::request::read_auth(workspace.get("authentication")),
            headers: super::request::fields(crate::json::list(workspace, "headers")),
            ..Collection::default()
        };
        for base in self.children(&id, "environment") {
            collection.variables.extend(environment(base).variables);
            let children = self.children(id_of(base).unwrap_or_default(), "environment");
            collection.environments.extend(children.map(environment));
        }
        note_scripts(workspace, "Collection", &mut collection.skipped);
        collection.items = self.items(&id, "", 0, &mut collection.skipped);
        Loaded::collection(collection)
    }

    fn items(&self, parent: &str, place: &str, depth: usize, skipped: &mut Vec<Skipped>) -> Vec<Item> {
        let mut found = Vec::new();
        for record in self.children.get(parent).into_iter().flatten() {
            let name = text(record, "name");
            let place = if place.is_empty() {
                name
            } else {
                format!("{place} / {name}")
            };
            match kind(record).as_str() {
                "request_group" if depth >= DEEPEST_GROUP => {
                    skipped.push(Skipped::new(place, "A folder that is nested too deeply"));
                }
                "request_group" => {
                    let mut group = folder(record);
                    note_scripts(record, &place, skipped);
                    group.items = self.items(id_of(record).unwrap_or_default(), &place, depth + 1, skipped);
                    found.push(Item::Folder(Box::new(group)));
                }
                "request" => {
                    note_scripts(record, &place, skipped);
                    found.push(Item::Request(Box::new(request(record))));
                }
                "grpc_request" => skipped.push(Skipped::new(place, "A gRPC request")),
                "websocket_request" => skipped.push(Skipped::new(place, "A WebSocket request")),
                "socketio_request" => skipped.push(Skipped::new(place, "A Socket.IO request")),
                "mcp_request" => skipped.push(Skipped::new(place, "An MCP request")),
                _ => {}
            }
        }
        found
    }
}

pub(crate) fn is_openapi(contents: &str) -> bool {
    let format = if contents.trim_start().starts_with('{') {
        Format::Json
    } else {
        Format::Yaml
    };
    parse_value(contents, format).is_ok_and(|value| value.get("openapi").is_some())
}

pub(crate) fn note_scripts(owner: &Value, place: &str, skipped: &mut Vec<Skipped>) {
    let scripts = owner.get("scripts").unwrap_or(owner);
    let names = ["preRequestScript", "afterResponseScript", "preRequest", "afterResponse"];
    if names.iter().any(|name| !text(scripts, name).trim().is_empty()) {
        skipped.push(Skipped::new(place, "Scripts"));
    }
}

fn id_of(record: &Value) -> Option<&str> {
    record.get("_id").and_then(Value::as_str)
}

fn sort_key(record: &Value) -> f64 {
    record.get("metaSortKey").and_then(Value::as_f64).unwrap_or(0.0)
}

fn kind(record: &Value) -> String {
    let kind = text(record, "_type");
    if !kind.is_empty() {
        return kind;
    }
    match text(record, "type").as_str() {
        "Workspace" => "workspace",
        "RequestGroup" => "request_group",
        "Request" => "request",
        "Environment" => "environment",
        "ApiSpec" => "api_spec",
        "GrpcRequest" => "grpc_request",
        "WebSocketRequest" => "websocket_request",
        "SocketIORequest" => "socketio_request",
        "McpRequest" => "mcp_request",
        _ => "",
    }
    .to_owned()
}

#[cfg(test)]
#[path = "../../tests/insomnia/records.rs"]
mod tests;
