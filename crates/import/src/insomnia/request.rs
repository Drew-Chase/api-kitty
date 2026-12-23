use serde_json::Value;

use super::templates::{plain, plain_values};
use crate::{
    auth,
    collection::{Auth, Body, Environment, Field, Folder, Part, Request, SavedResponse, Variable},
    json::{flag, leaves, list, optional_text, text, variables_in},
    postman::raw_body,
};

pub(crate) fn request(value: &Value) -> Request {
    let headers = fields(list(value, "headers"));
    Request {
        name: text(value, "name"),
        description: description(value),
        method: optional_text(value, "method").unwrap_or_else(|| "GET".to_owned()),
        url: plain(&text(value, "url")),
        path_values: fields(list(value, "pathParameters")),
        query: fields(list(value, "parameters")),
        body: body(value.get("body")),
        headers,
        auth: read_auth(value.get("authentication")),
        variables: Vec::new(),
        responses: list(value, "examples").iter().map(example).collect(),
    }
}

pub(crate) fn description(value: &Value) -> Option<String> {
    optional_text(value, "description").or_else(|| optional_text(value.get("meta")?, "description"))
}

pub(crate) fn folder(value: &Value) -> Folder {
    let environment = value.get("environment").unwrap_or(&Value::Null);
    Folder {
        name: text(value, "name"),
        auth: read_auth(value.get("authentication")),
        headers: fields(list(value, "headers")),
        variables: variables(environment, value),
        items: Vec::new(),
    }
}

pub(crate) fn environment(value: &Value) -> Environment {
    Environment {
        name: text(value, "name"),
        variables: variables(value.get("data").unwrap_or(&Value::Null), value),
    }
}

fn variables(data: &Value, owner: &Value) -> Vec<Variable> {
    let confidential: Vec<String> = list(owner, "confidentialKeys")
        .iter()
        .map(crate::json::scalar)
        .collect();
    let pairs = list(owner, "kvPairData");
    let hidden = pairs.iter().filter(|pair| text(pair, "type") == "secret");
    let hidden: Vec<String> = hidden.map(|pair| text(pair, "name")).collect();
    let named = variables_in(data).into_iter().map(|(name, value)| {
        let top = name.split('.').next().unwrap_or_default();
        Variable {
            secret: name.starts_with("vault.")
                || name.starts_with("__insomnia_vault")
                || confidential
                    .iter()
                    .chain(&hidden)
                    .any(|known| *known == name || known == top),
            value: plain(&value),
            name,
            enabled: true,
        }
    });
    named.collect()
}

pub(crate) fn read_auth(value: Option<&Value>) -> Auth {
    let Some(value) = value.filter(|value| value.as_object().is_some_and(|fields| !fields.is_empty())) else {
        return Auth::default();
    };
    if flag(value, "disabled") {
        return Auth::none();
    }
    let mut value = value.clone();
    plain_values(&mut value);
    auth::read(&text(&value, "type"), &leaves(&value))
}

fn field(value: &Value) -> Field {
    Field {
        name: plain(&text(value, "name")),
        value: plain(&text(value, "value")),
        description: optional_text(value, "description"),
        enabled: !flag(value, "disabled"),
    }
}

pub(crate) fn fields(values: &[Value]) -> Vec<Field> {
    let fields = values.iter().map(field);
    fields.filter(|field| !field.name.is_empty()).collect()
}

fn body(value: Option<&Value>) -> Body {
    let Some(value) = value else {
        return Body::None;
    };
    let media_type = text(value, "mimeType");
    let content = plain(&text(value, "text"));
    let parameters = list(value, "params");
    match media_type.as_str() {
        "application/x-www-form-urlencoded" => Body::Form(fields(parameters)),
        "multipart/form-data" => {
            let parts = parameters.iter().map(|value| Part {
                field: field(value),
                is_file: text(value, "type") == "file",
            });
            Body::Multipart(parts.filter(|part| !part.field.name.is_empty()).collect())
        }
        "application/graphql" => graphql(&content),
        "" if content.trim().is_empty() => Body::None,
        _ if value.get("fileName").is_some() || media_type == "application/octet-stream" => Body::File {
            media_type: if media_type.is_empty() {
                "application/octet-stream".to_owned()
            } else {
                media_type
            },
        },
        _ => raw_body(content, "", Some(&media_type)),
    }
}

fn graphql(content: &str) -> Body {
    let read: Value = serde_json::from_str(content).unwrap_or_default();
    let variables = match read.get("variables") {
        Some(Value::String(text)) => text.clone(),
        Some(value) if !value.is_null() => value.to_string(),
        _ => String::new(),
    };
    Body::GraphQl {
        query: text(&read, "query"),
        variables,
    }
}

fn example(value: &Value) -> SavedResponse {
    let response = value.get("response").unwrap_or(value);
    let headers = fields(list(response, "headers"));
    let content_type = headers
        .into_iter()
        .find(|header| header.name.eq_ignore_ascii_case("content-type"));
    let status = ["statusCode", "status", "code"]
        .iter()
        .find_map(|name| response.get(*name)?.as_u64());
    let media_type = content_type.map(|header| header.value);
    SavedResponse {
        name: text(value, "name"),
        status: status.and_then(|status| u16::try_from(status).ok()),
        media_type: media_type.or_else(|| optional_text(response, "mimeType")),
        body: text(response, "body"),
    }
}
