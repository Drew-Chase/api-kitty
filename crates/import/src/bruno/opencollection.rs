use serde_json::Value;

use super::bru::{Read, Settings, media_type_of};
use crate::{
    auth,
    collection::{
        Auth, AuthKind, Body, Collection, Environment, Field, Folder, Item, Part, Request, SavedResponse, Skipped,
        Variable,
    },
    json::{flag, leaves, list, optional_text, scalar, text},
};

pub(crate) fn read_bundle(value: &Value) -> Option<Collection> {
    value.get("opencollection")?;
    let settings = settings(value);
    let mut skipped = Vec::new();
    note(&mut skipped, "Collection", settings.left_out);
    let items = items(value, "", &mut skipped);
    Some(Collection {
        name: settings.item.name,
        description: settings.item.description,
        version: optional_text(&value["info"], "version"),
        auth: settings.item.folder.auth,
        headers: settings.item.folder.headers,
        variables: settings.item.folder.variables,
        environments: environments(value),
        items,
        skipped,
    })
}

pub(crate) fn environments(root: &Value) -> Vec<Environment> {
    let listed = root.get("config").map(|config| list(config, "environments"));
    listed
        .into_iter()
        .flatten()
        .map(|value| environment(value, ""))
        .collect()
}

fn note(skipped: &mut Vec<Skipped>, place: &str, left_out: Vec<String>) {
    skipped.extend(left_out.into_iter().map(|what| Skipped::new(place, what)));
}

fn items(parent: &Value, place: &str, skipped: &mut Vec<Skipped>) -> Vec<Item> {
    let mut found = Vec::new();
    for value in list(parent, "items") {
        let name = text(&value["info"], "name");
        let place = if place.is_empty() {
            name.clone()
        } else {
            format!("{place} / {name}")
        };
        if text(&value["info"], "type") == "folder" || value.get("items").is_some() {
            let settings = settings(value);
            note(skipped, &place, settings.left_out);
            found.push(Item::Folder(Box::new(Folder {
                name,
                items: items(value, &place, skipped),
                ..settings.item.folder
            })));
            continue;
        }
        let read = request(value, &name);
        note(skipped, &place, read.left_out);
        found.extend(read.item.map(|request| Item::Request(Box::new(request))));
    }
    found
}

pub(crate) fn settings(value: &Value) -> Read<Settings> {
    let info = &value["info"];
    let defaults = &value["request"];
    let mut auth = auth(defaults.get("auth"));
    if auth.kind == AuthKind::None {
        auth = Auth::default();
    }
    Read {
        order: info.get("seq").and_then(Value::as_f64),
        left_out: scripts(defaults),
        item: Settings {
            name: text(info, "name"),
            description: optional_text(value, "docs").or_else(|| optional_text(info, "description")),
            folder: Folder {
                auth,
                headers: fields(list(defaults, "headers")),
                variables: variables(list(defaults, "variables")),
                ..Folder::default()
            },
        },
    }
}

pub(crate) fn request(value: &Value, file_name: &str) -> Read<Option<Request>> {
    let info = &value["info"];
    let order = info.get("seq").and_then(Value::as_f64);
    let is_graphql = value.get("graphql").is_some();
    let Some(details) = value.get("http").or_else(|| value.get("graphql")) else {
        return Read {
            item: None,
            order,
            left_out: vec![other_kind(value)],
        };
    };
    let mut left_out = scripts(&value["runtime"]);
    let name = optional_text(info, "name").unwrap_or_else(|| file_name.to_owned());
    let method = optional_text(details, "method").unwrap_or_else(|| "GET".to_owned());
    let parameters = list(details, "params");
    let placed = |place: &str| {
        let chosen = parameters.iter().filter(|value| text(value, "type") == place);
        chosen.map(field).collect::<Vec<Field>>()
    };
    let (body, has_others) = chosen(details.get("body"));
    if has_others {
        left_out.push("Other versions of the body. Only the selected one is kept".to_owned());
    }
    let request = Request {
        name,
        description: optional_text(value, "docs").or_else(|| optional_text(info, "description")),
        method: method.to_ascii_uppercase(),
        url: text(details, "url"),
        path_values: placed("path"),
        query: placed("query"),
        headers: fields(list(details, "headers")),
        body: match body {
            Some(body) if is_graphql => graphql(body),
            Some(body) => read_body(body),
            None => Body::None,
        },
        auth: match details.get("auth") {
            Some(value) => auth(Some(value)),
            None => Auth::none(),
        },
        variables: variables(list(&value["runtime"], "variables")),
        responses: list(value, "examples").iter().filter_map(example).collect(),
    };
    Read {
        item: Some(request),
        order,
        left_out,
    }
}

fn other_kind(value: &Value) -> String {
    let kinds = [("grpc", "gRPC"), ("websocket", "WebSocket"), ("ws", "WebSocket")];
    let kind = text(&value["info"], "type");
    let found = kinds
        .iter()
        .find(|(name, _)| value.get(*name).is_some() || kind == *name);
    match found {
        Some((_, name)) => format!("A {name} request"),
        None => "An item that isn't an HTTP request".to_owned(),
    }
}

fn scripts(owner: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let scripts = owner.get("scripts");
    let entries = scripts.and_then(Value::as_array).map_or(0, Vec::len);
    let named = scripts.and_then(Value::as_object).map_or(0, serde_json::Map::len);
    if entries + named > 0 {
        found.push("Scripts".to_owned());
    }
    if !list(owner, "assertions").is_empty() {
        found.push("Tests".to_owned());
    }
    found
}

fn chosen(value: Option<&Value>) -> (Option<&Value>, bool) {
    let Some(variants) = value.and_then(Value::as_array) else {
        return (value, false);
    };
    let selected = variants.iter().find(|variant| flag(variant, "selected"));
    let body = selected.or(variants.first()).and_then(|variant| variant.get("body"));
    (body, variants.len() > 1)
}

fn auth(value: Option<&Value>) -> Auth {
    match value {
        Some(Value::String(kind)) => auth::read(kind, &[]),
        Some(value) => auth::read(&text(value, "type"), &leaves(value)),
        None => Auth::default(),
    }
}

fn fields(values: &[Value]) -> Vec<Field> {
    values.iter().map(field).collect()
}

fn field(value: &Value) -> Field {
    Field {
        name: text(value, "name"),
        value: text(value, "value"),
        description: optional_text(value, "description"),
        enabled: !flag(value, "disabled"),
    }
}

pub(crate) fn variables(values: &[Value]) -> Vec<Variable> {
    values
        .iter()
        .map(|value| Variable {
            name: text(value, "name"),
            value: value.get("value").map(variable_value).unwrap_or_default(),
            secret: flag(value, "secret"),
            enabled: !flag(value, "disabled"),
        })
        .collect()
}

fn variable_value(value: &Value) -> String {
    match value {
        Value::Array(variants) => {
            let selected = variants.iter().find(|variant| flag(variant, "selected"));
            let chosen = selected.or(variants.first()).and_then(|variant| variant.get("value"));
            chosen.map(single_value).unwrap_or_default()
        }
        other => single_value(other),
    }
}

fn single_value(value: &Value) -> String {
    value.get("data").map_or_else(|| scalar(value), scalar)
}

fn graphql(body: &Value) -> Body {
    let variables = match body.get("variables") {
        Some(Value::String(text)) => text.clone(),
        Some(value) if !value.is_null() => value.to_string(),
        _ => String::new(),
    };
    Body::GraphQl {
        query: text(body, "query"),
        variables,
    }
}

fn read_body(body: &Value) -> Body {
    let data = text(body, "data");
    let written = |media_type: &str| Body::Text {
        media_type: media_type.to_owned(),
        text: data.clone(),
    };
    match text(body, "type").as_str() {
        "json" => Body::Json(data),
        "text" => written("text/plain"),
        "xml" => written("application/xml"),
        "sparql" => written("application/sparql-query"),
        "graphql" => graphql(body),
        "form-urlencoded" => Body::Form(fields(list(body, "data"))),
        "multipart-form" => {
            let parts = list(body, "data").iter().map(|value| Part {
                field: field(value),
                is_file: text(value, "type") == "file",
            });
            Body::Multipart(parts.collect())
        }
        "file" => {
            let files = list(body, "data");
            let selected = files.iter().find(|file| flag(file, "selected")).or(files.first());
            let media_type = selected.and_then(|file| optional_text(file, "contentType"));
            Body::File {
                media_type: media_type.unwrap_or_else(|| "application/octet-stream".to_owned()),
            }
        }
        _ => Body::None,
    }
}

fn example(value: &Value) -> Option<SavedResponse> {
    let response = value.get("response")?;
    let headers = fields(list(response, "headers"));
    let content_type = headers
        .into_iter()
        .find(|header| header.name.eq_ignore_ascii_case("content-type"));
    let body = &response["body"];
    Some(SavedResponse {
        name: text(value, "name"),
        status: response
            .get("status")
            .and_then(Value::as_u64)
            .and_then(|status| u16::try_from(status).ok()),
        media_type: content_type
            .map(|header| header.value)
            .or_else(|| media_type_of(&text(body, "type"))),
        body: text(body, "data"),
    })
}

pub(crate) fn environment(value: &Value, file_name: &str) -> Environment {
    Environment {
        name: optional_text(value, "name").unwrap_or_else(|| file_name.to_owned()),
        variables: variables(list(value, "variables")),
    }
}
