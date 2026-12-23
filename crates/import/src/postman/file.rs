use serde_json::Value;

use crate::{
    auth,
    collection::{Auth, Body, Collection, Field, Folder, Item, Part, Request, SavedResponse, Skipped, Variable},
    json::{flag, list, optional_text, scalar, text},
};

pub(crate) fn read(value: &Value) -> Option<Collection> {
    let root = value
        .get("collection")
        .filter(|inner| inner.is_object())
        .unwrap_or(value);
    let info = root.get("info")?;
    let has_schema = text(info, "schema").contains("collection/v2") || info.get("_postman_id").is_some();
    if !has_schema || !root.get("item")?.is_array() {
        return None;
    }
    let mut skipped = Vec::new();
    note_scripts(root, "Collection", &mut skipped);
    let version = info.get("version");
    Some(Collection {
        name: text(info, "name"),
        description: optional_text(info, "description"),
        version: version.and_then(version_text),
        auth: read_auth(root.get("auth")),
        headers: Vec::new(),
        variables: variables(list(root, "variable")),
        environments: Vec::new(),
        items: items(list(root, "item"), "", &mut skipped),
        skipped,
    })
}

fn version_text(version: &Value) -> Option<String> {
    if version.is_object() {
        let part = |name| Some(scalar(version.get(name)?)).filter(|part| !part.is_empty());
        return Some([part("major")?, part("minor")?, part("patch")?].join("."));
    }
    Some(scalar(version)).filter(|version| !version.is_empty())
}

fn note_scripts(owner: &Value, place: &str, skipped: &mut Vec<Skipped>) {
    let has_code = |event: &&Value| match &event["script"]["exec"] {
        Value::Array(lines) => lines.iter().any(|line| !scalar(line).trim().is_empty()),
        code => !scalar(code).trim().is_empty(),
    };
    for event in list(owner, "event").iter().filter(has_code) {
        let what = if text(event, "listen") == "test" {
            "Tests"
        } else {
            "Scripts"
        };
        skipped.push(Skipped::new(place, what));
    }
}

fn items(values: &[Value], place: &str, skipped: &mut Vec<Skipped>) -> Vec<Item> {
    let mut found = Vec::new();
    for value in values {
        let name = text(value, "name");
        let place = if place.is_empty() {
            name.clone()
        } else {
            format!("{place} / {name}")
        };
        note_scripts(value, &place, skipped);
        if value.get("item").is_some() {
            found.push(Item::Folder(Box::new(Folder {
                name,
                auth: read_auth(value.get("auth")),
                headers: Vec::new(),
                variables: variables(list(value, "variable")),
                items: items(list(value, "item"), &place, skipped),
            })));
        } else if let Some(request) = request(value, name) {
            found.push(Item::Request(Box::new(request)));
        } else {
            skipped.push(Skipped::new(place, "An item without a request"));
        }
    }
    found
}

fn request(item: &Value, name: String) -> Option<Request> {
    let request = item.get("request")?;
    let responses = list(item, "response").iter().map(response).collect();
    if let Value::String(url) = request {
        return Some(Request {
            name,
            method: "GET".to_owned(),
            url: url.clone(),
            responses,
            ..Request::default()
        });
    }
    let headers = headers(request.get("header"));
    let content_type = headers
        .iter()
        .find(|header| header.enabled && header.name.eq_ignore_ascii_case("content-type"))
        .map(|header| header.value.clone());
    let url = &request["url"];
    Some(Request {
        name,
        description: optional_text(request, "description").or_else(|| optional_text(item, "description")),
        method: optional_text(request, "method").unwrap_or_else(|| "GET".to_owned()),
        url: address(url),
        path_values: fields(list(url, "variable")),
        query: fields(list(url, "query")),
        body: body(&request["body"], content_type.as_deref()),
        headers,
        auth: read_auth(request.get("auth")),
        variables: variables(list(item, "variable")),
        responses,
    })
}

fn address(url: &Value) -> String {
    if let Value::String(url) = url {
        return url.clone();
    }
    if let Some(raw) = optional_text(url, "raw") {
        return raw;
    }
    let joined = |name: &str, separator: &str| match url.get(name) {
        Some(Value::Array(parts)) => {
            let parts = parts
                .iter()
                .map(|part| part.get("value").map_or_else(|| scalar(part), scalar));
            parts.collect::<Vec<String>>().join(separator)
        }
        Some(value) => scalar(value),
        None => String::new(),
    };
    let scheme = optional_text(url, "protocol").map(|scheme| format!("{scheme}://"));
    let port = optional_text(url, "port").map(|port| format!(":{port}"));
    let path = joined("path", "/");
    format!(
        "{}{}{}/{}",
        scheme.unwrap_or_default(),
        joined("host", "."),
        port.unwrap_or_default(),
        path.trim_start_matches('/')
    )
}

fn field(value: &Value) -> Field {
    Field {
        name: text(value, "key"),
        value: text(value, "value"),
        description: optional_text(value, "description"),
        enabled: !flag(value, "disabled"),
    }
}

fn fields(values: &[Value]) -> Vec<Field> {
    values.iter().filter(|value| value.is_object()).map(field).collect()
}

fn headers(value: Option<&Value>) -> Vec<Field> {
    match value {
        Some(Value::Array(values)) => fields(values),
        Some(Value::String(lines)) => {
            let pairs = lines.lines().filter_map(|line| line.split_once(':'));
            pairs
                .map(|(name, value)| Field::new(name.trim(), value.trim()))
                .collect()
        }
        _ => Vec::new(),
    }
}

fn variables(values: &[Value]) -> Vec<Variable> {
    values
        .iter()
        .map(|value| Variable {
            name: optional_text(value, "key").unwrap_or_else(|| text(value, "id")),
            value: text(value, "value"),
            secret: text(value, "type") == "secret",
            enabled: !flag(value, "disabled"),
        })
        .collect()
}

fn read_auth(value: Option<&Value>) -> Auth {
    let Some(value) = value.filter(|value| value.is_object()) else {
        return Auth::default();
    };
    let kind = text(value, "type");
    let attributes: Vec<(String, String)> = match value.get(&kind) {
        Some(Value::Array(pairs)) => pairs
            .iter()
            .map(|pair| (text(pair, "key"), text(pair, "value")))
            .collect(),
        Some(Value::Object(pairs)) => pairs
            .iter()
            .map(|(name, value)| (name.clone(), scalar(value)))
            .collect(),
        _ => Vec::new(),
    };
    auth::read(&kind, &attributes)
}

fn body(body: &Value, content_type: Option<&str>) -> Body {
    if flag(body, "disabled") {
        return Body::None;
    }
    match text(body, "mode").as_str() {
        "raw" => raw_body(
            text(body, "raw"),
            &text(&body["options"]["raw"], "language"),
            content_type,
        ),
        "urlencoded" => Body::Form(fields(list(body, "urlencoded"))),
        "formdata" => {
            let parts = list(body, "formdata").iter().map(|value| Part {
                field: field(value),
                is_file: text(value, "type") == "file",
            });
            Body::Multipart(parts.collect())
        }
        "file" => Body::File {
            media_type: "application/octet-stream".to_owned(),
        },
        "graphql" => Body::GraphQl {
            query: text(&body["graphql"], "query"),
            variables: match &body["graphql"]["variables"] {
                Value::Null => String::new(),
                Value::String(text) => text.clone(),
                other => other.to_string(),
            },
        },
        _ => Body::None,
    }
}

pub(crate) fn raw_body(text: String, language: &str, content_type: Option<&str>) -> Body {
    if text.trim().is_empty() {
        return Body::None;
    }
    let essence = content_type
        .and_then(|value| value.split(';').next())
        .unwrap_or_default();
    let essence = essence.trim().to_ascii_lowercase();
    let looks_like_json = essence.is_empty() && text.trim_start().starts_with(['{', '[']);
    if language == "json" || crate::convert::is_json(&essence) || (language != "text" && looks_like_json) {
        return Body::Json(text);
    }
    let usual = match language {
        "xml" => "application/xml",
        "html" => "text/html",
        "javascript" => "application/javascript",
        _ => "text/plain",
    };
    Body::Text {
        media_type: if essence.is_empty() { usual.to_owned() } else { essence },
        text,
    }
}

fn response(value: &Value) -> SavedResponse {
    let headers = headers(value.get("header"));
    let content_type = headers
        .into_iter()
        .find(|header| header.name.eq_ignore_ascii_case("content-type"));
    SavedResponse {
        name: text(value, "name"),
        status: value
            .get("code")
            .and_then(Value::as_u64)
            .and_then(|status| u16::try_from(status).ok()),
        media_type: content_type.map(|header| header.value),
        body: text(value, "body"),
    }
}

#[cfg(test)]
#[path = "../../tests/postman/file.rs"]
mod tests;
