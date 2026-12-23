use serde_json::Value;

use super::{
    records::{Records, note_scripts},
    request::{description, environment, fields, folder, read_auth, request},
};
use crate::{
    Loaded,
    collection::{Collection, Item, Skipped},
    json::{list, text},
    source::{Content, SpecSource},
};

pub(crate) fn read_export(value: &Value) -> Option<Vec<Loaded>> {
    if text(value, "_type") == "export" && value.get("resources").is_some() {
        let records = Records::new(list(value, "resources").iter().cloned());
        return Some(
            records
                .workspaces
                .iter()
                .map(|workspace| records.load(workspace))
                .collect(),
        );
    }
    let kind = text(value, "type");
    let is_known = kind.starts_with("collection.insomnia.rest/5") || kind.starts_with("spec.insomnia.rest/5");
    is_known.then(|| vec![version_5(value)])
}

fn version_5(value: &Value) -> Loaded {
    let name = text(value, "name");
    let mut skipped = Vec::new();
    note_scripts(value, "Collection", &mut skipped);
    let items = items(list(value, "collection"), "", &mut skipped);
    if let Some(source) = spec_of(&value["spec"]) {
        return Loaded(Content::Spec {
            name,
            source,
            requests: count(&items),
        });
    }
    let base = environment(&value["environments"]);
    let children = list(&value["environments"], "subEnvironments").iter();
    Loaded::collection(Collection {
        name,
        description: description(value),
        version: None,
        auth: read_auth(value.get("authentication")),
        headers: fields(list(value, "headers")),
        variables: base.variables,
        environments: children.map(environment).collect(),
        items,
        skipped,
    })
}

fn spec_of(spec: &Value) -> Option<SpecSource> {
    match spec.get("contents")? {
        Value::String(contents) if super::records::is_openapi(contents) => Some(SpecSource::Text(contents.clone())),
        contents if contents.get("openapi").is_some() => Some(SpecSource::Value(contents.clone())),
        _ => None,
    }
}

fn count(items: &[Item]) -> usize {
    let counts = items.iter().map(|item| match item {
        Item::Folder(folder) => count(&folder.items),
        Item::Request(_) => 1,
    });
    counts.sum()
}

fn items(values: &[Value], place: &str, skipped: &mut Vec<Skipped>) -> Vec<Item> {
    let mut found = Vec::new();
    let mut values: Vec<&Value> = values.iter().collect();
    values.sort_by(|left, right| sort_key(left).total_cmp(&sort_key(right)));
    for value in values {
        let name = text(value, "name");
        let place = if place.is_empty() {
            name
        } else {
            format!("{place} / {name}")
        };
        if value.get("children").is_some() {
            let mut group = folder(value);
            note_scripts(value, &place, skipped);
            group.items = items(list(value, "children"), &place, skipped);
            found.push(Item::Folder(Box::new(group)));
        } else if value.get("method").is_some() {
            note_scripts(value, &place, skipped);
            found.push(Item::Request(Box::new(request(value))));
        } else {
            skipped.push(Skipped::new(place, other_kind(value)));
        }
    }
    found
}

fn sort_key(value: &Value) -> f64 {
    value["meta"].get("sortKey").and_then(Value::as_f64).unwrap_or(0.0)
}

fn other_kind(value: &Value) -> &'static str {
    let id = text(&value["meta"], "id");
    if id.starts_with("ws-req") {
        "A WebSocket request"
    } else if id.starts_with("socketio") {
        "A Socket.IO request"
    } else if id.starts_with("greq") || value.get("protoMethodName").is_some() {
        "A gRPC request"
    } else {
        "An item that isn't an HTTP request"
    }
}
