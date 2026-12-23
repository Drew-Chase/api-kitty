use super::blocks::{Blocks, argument_of, fields, names, value_of};
use crate::{
    auth,
    collection::{Auth, AuthKind, Body, Environment, Field, Folder, Part, Request, SavedResponse, Variable},
};

const METHODS: [&str; 9] = [
    "get", "post", "put", "delete", "patch", "options", "head", "connect", "trace",
];

pub(crate) struct Read<T> {
    pub item: T,
    pub order: Option<f64>,
    pub left_out: Vec<String>,
}

pub(crate) struct Settings {
    pub name: String,
    pub description: Option<String>,
    pub folder: Folder,
}

pub(crate) fn request(text: &str, file_name: &str) -> Result<Read<Option<Request>>, String> {
    let blocks = Blocks::read(text)?;
    let meta = blocks.fields("meta");
    let mut left_out = scripts(&blocks);
    let order = value_of(&meta, "seq").parse().ok();
    let name = Some(value_of(&meta, "name")).filter(|name| !name.is_empty());
    let name = name.unwrap_or_else(|| file_name.to_owned());
    let Some((method, target)) = target(&blocks) else {
        left_out = vec![format!("A {} request", kind_of(&value_of(&meta, "type")))];
        return Ok(Read {
            item: None,
            order,
            left_out,
        });
    };
    let mut query = blocks.fields("params:query");
    if query.is_empty() {
        query = blocks.fields("query");
    }
    let mut responses = Vec::new();
    for block in blocks.blocks.iter().filter(|block| block.name == "example") {
        responses.extend(example(&block.text)?);
    }
    let request = Request {
        name,
        description: blocks.text("docs").map(str::to_owned),
        method,
        url: value_of(&target, "url"),
        path_values: blocks.fields("params:path"),
        query,
        headers: blocks.fields("headers"),
        body: body(&value_of(&target, "body"), &blocks),
        auth: request_auth(&value_of(&target, "auth"), &blocks),
        variables: variables(&blocks),
        responses,
    };
    Ok(Read {
        item: Some(request),
        order,
        left_out,
    })
}

fn target(blocks: &Blocks) -> Option<(String, Vec<Field>)> {
    let named = METHODS.iter().find(|method| blocks.text(method).is_some());
    if let Some(method) = named {
        return Some((method.to_ascii_uppercase(), blocks.fields(method)));
    }
    blocks.text("http")?;
    let target = blocks.fields("http");
    Some((value_of(&target, "method").to_ascii_uppercase(), target))
}

fn kind_of(kind: &str) -> &str {
    match kind {
        "grpc" => "gRPC",
        "ws" => "WebSocket",
        "" => "nameless",
        other => other,
    }
}

fn request_auth(mode: &str, blocks: &Blocks) -> Auth {
    if mode.is_empty() {
        return Auth::none();
    }
    auth(mode, blocks)
}

fn auth(mode: &str, blocks: &Blocks) -> Auth {
    let name = match mode {
        "akamai-edgegrid" | "edgegrid" => "auth:akamai-edgegrid".to_owned(),
        _ => format!("auth:{mode}"),
    };
    let found = blocks.fields(&name).into_iter();
    let pairs: Vec<(String, String)> = found.map(|field| (field.name, field.value)).collect();
    auth::read(mode, &pairs)
}

fn scripts(blocks: &Blocks) -> Vec<String> {
    let has = |name: &str| blocks.text(name).is_some_and(|text| !text.trim().is_empty());
    let mut found = Vec::new();
    if has("script:pre-request") || has("script:post-response") {
        found.push("Scripts".to_owned());
    }
    if has("tests") || has("assert") {
        found.push("Tests".to_owned());
    }
    found
}

fn variables(blocks: &Blocks) -> Vec<Variable> {
    let mut found: Vec<Variable> = ["vars:pre-request", "vars"]
        .iter()
        .flat_map(|name| blocks.fields(name))
        .map(|field| Variable {
            name: field.name.trim_start_matches('@').to_owned(),
            value: field.value,
            secret: false,
            enabled: field.enabled,
        })
        .collect();
    let secret_names = blocks.text("vars:secret").map(names).unwrap_or_default();
    found.extend(secret_names.into_iter().map(|name| Variable {
        secret: true,
        ..Variable::new(name, "")
    }));
    found
}

fn body(mode: &str, blocks: &Blocks) -> Body {
    let text = |name: &str| blocks.text(name).unwrap_or_default().to_owned();
    let written = |media_type: &str, name: &str| Body::Text {
        media_type: media_type.to_owned(),
        text: text(name),
    };
    match mode {
        "json" if blocks.text("body:json").is_none() => Body::Json(text("body")),
        "json" => Body::Json(text("body:json")),
        "text" => written("text/plain", "body:text"),
        "xml" => written("application/xml", "body:xml"),
        "sparql" => written("application/sparql-query", "body:sparql"),
        "formUrlEncoded" | "form-urlencoded" => Body::Form(blocks.fields("body:form-urlencoded")),
        "multipartForm" | "multipart-form" => {
            Body::Multipart(blocks.fields("body:multipart-form").into_iter().map(part).collect())
        }
        "graphql" => Body::GraphQl {
            query: text("body:graphql"),
            variables: text("body:graphql:vars"),
        },
        "file" => file_body(&blocks.fields("body:file")),
        _ => Body::None,
    }
}

fn part(mut field: Field) -> Part {
    let is_file = field.value.starts_with("@file(");
    if is_file {
        field.value.clear();
    } else if let Some((value, _)) = field.value.split_once("@contentType(") {
        field.value = value.trim_end().to_owned();
    }
    Part { field, is_file }
}

fn file_body(files: &[Field]) -> Body {
    let chosen = files.iter().find(|file| file.enabled).or(files.first());
    let media_type = chosen.and_then(|file| argument_of(&file.value, "@contentType"));
    Body::File {
        media_type: media_type.unwrap_or_else(|| "application/octet-stream".to_owned()),
    }
}

fn example(text: &str) -> Result<Option<SavedResponse>, String> {
    let example = Blocks::read(text)?;
    let about = fields(&example.rest);
    let response = example.inside("response")?;
    if response.blocks.is_empty() {
        return Ok(None);
    }
    let headers = response.fields("headers");
    let status = response.fields("status");
    let body = response.fields("body");
    let content_type = headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("content-type"));
    let media_type = content_type.map(|header| header.value.clone());
    Ok(Some(SavedResponse {
        name: value_of(&about, "name"),
        status: value_of(&status, "code").parse().ok(),
        media_type: media_type.or_else(|| media_type_of(&value_of(&body, "type"))),
        body: value_of(&body, "content"),
    }))
}

pub(crate) fn media_type_of(kind: &str) -> Option<String> {
    let media_type = match kind {
        "json" => "application/json",
        "xml" => "application/xml",
        "html" => "text/html",
        "text" => "text/plain",
        "binary" => "application/octet-stream",
        _ => return None,
    };
    Some(media_type.to_owned())
}

pub(crate) fn settings(text: &str) -> Result<Read<Settings>, String> {
    let blocks = Blocks::read(text)?;
    let meta = blocks.fields("meta");
    let mut auth = auth(&value_of(&blocks.fields("auth"), "mode"), &blocks);
    if auth.kind == AuthKind::None {
        auth = Auth::default();
    }
    Ok(Read {
        order: value_of(&meta, "seq").parse().ok(),
        left_out: scripts(&blocks),
        item: Settings {
            name: value_of(&meta, "name"),
            description: blocks.text("docs").map(str::to_owned),
            folder: Folder {
                auth,
                headers: blocks.fields("headers"),
                variables: variables(&blocks),
                ..Folder::default()
            },
        },
    })
}

pub(crate) fn environment(text: &str, name: &str) -> Result<Environment, String> {
    let blocks = Blocks::read(text)?;
    Ok(Environment {
        name: name.to_owned(),
        variables: variables(&blocks),
    })
}
