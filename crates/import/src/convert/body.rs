use serde_json::{Map, Value, json};

use super::{
    json_text, schema,
    secrets::{Secrets, is_secret_name},
    variables::{Lookup, Piece, Scope, pieces},
};
use crate::collection::{Body, Field, SavedResponse};

const LARGEST_EXAMPLE: usize = 256 * 1024;
const FORM: &str = "application/x-www-form-urlencoded";
const MULTIPART: &str = "multipart/form-data";
const JSON: &str = "application/json";

#[derive(Default)]
pub(crate) struct Sample {
    pub media_type: String,
    pub value: Option<Value>,
    pub keeps_example: bool,
    pub fields: Vec<FormField>,
    pub is_file: bool,
}

pub(crate) struct FormField {
    pub name: String,
    pub description: Option<String>,
    pub is_file: bool,
    pub is_secret: bool,
}

#[derive(Default)]
pub(crate) struct Findings {
    pub secrets: Vec<String>,
    pub problems: Vec<String>,
}

pub(crate) fn of_request(
    body: &Body,
    content_type: Option<&str>,
    scope: &Scope,
    secrets: &Secrets,
    findings: &mut Findings,
) -> Option<Sample> {
    let named = |usual: &str| content_type.and_then(essence).unwrap_or_else(|| usual.to_owned());
    match body {
        Body::None => None,
        Body::Json(text) if text.trim().is_empty() => None,
        Body::Json(text) => {
            let media_type = named(JSON);
            Some(json_sample(media_type, text, scope, secrets, findings))
        }
        Body::Text { media_type, text } => Some(text_sample(named(media_type), text, scope, secrets, findings)),
        Body::Form(fields) => {
            let fields = fields.iter().map(|field| (field, false));
            Some(form_sample(FORM, fields, scope, secrets, findings))
        }
        Body::Multipart(parts) => {
            let fields = parts.iter().map(|part| (&part.field, part.is_file));
            Some(form_sample(MULTIPART, fields, scope, secrets, findings))
        }
        Body::File { media_type } => Some(Sample {
            media_type: named(media_type),
            is_file: true,
            ..Sample::default()
        }),
        Body::GraphQl { query, variables } => {
            let variables = json_text::read(variables, scope).unwrap_or_else(|| json!({}));
            let text = json!({ "query": secrets.clean(&filled(query, scope)), "variables": variables }).to_string();
            Some(json_sample(JSON.to_owned(), &text, scope, secrets, findings))
        }
    }
}

pub(crate) fn of_response(
    response: &SavedResponse,
    scope: &Scope,
    secrets: &Secrets,
    findings: &mut Findings,
) -> Option<Sample> {
    if response.body.trim().is_empty() {
        return None;
    }
    let looks_like_json = response.body.trim_start().starts_with(['{', '[']);
    let usual = if looks_like_json { JSON } else { "text/plain" };
    let media_type = response.media_type.as_deref().and_then(essence);
    let media_type = media_type.unwrap_or_else(|| usual.to_owned());
    Some(if is_json(&media_type) {
        json_sample(media_type, &response.body, scope, secrets, findings)
    } else {
        text_sample(media_type, &response.body, scope, secrets, findings)
    })
}

pub(crate) fn essence(content_type: &str) -> Option<String> {
    let bare = content_type.split(';').next()?.trim().to_ascii_lowercase();
    let is_plain = |part: &str| {
        let allowed = |character: char| character.is_ascii_alphanumeric() || "!#$&^_.+-*".contains(character);
        !part.is_empty() && part.chars().all(allowed)
    };
    let (kind, name) = bare.split_once('/')?;
    (is_plain(kind) && is_plain(name)).then_some(bare)
}

pub(crate) fn is_json(essence: &str) -> bool {
    essence.ends_with("/json") || essence.ends_with("+json")
}

fn json_sample(media_type: String, text: &str, scope: &Scope, secrets: &Secrets, findings: &mut Findings) -> Sample {
    let mut sample = Sample {
        media_type,
        keeps_example: text.len() <= LARGEST_EXAMPLE,
        ..Sample::default()
    };
    if !sample.keeps_example {
        findings.problems.push("It is too large".to_owned());
    }
    match json_text::read(text, scope).filter(|value| schema::depth(value) <= schema::MAX_DEPTH) {
        Some(mut value) => {
            secrets.clean_json(&mut value, &mut findings.secrets);
            note_secret_variables(text, scope, findings);
            sample.value = Some(value);
        }
        None => findings
            .problems
            .push("It isn't valid JSON, or it is nested too deeply".to_owned()),
    }
    sample
}

fn text_sample(media_type: String, text: &str, scope: &Scope, secrets: &Secrets, findings: &mut Findings) -> Sample {
    note_secret_variables(text, scope, findings);
    let filled = filled(text, scope);
    let cleaned = secrets.clean_plain_text(&filled);
    if cleaned != filled {
        findings.secrets.push("values".to_owned());
    }
    Sample {
        media_type,
        keeps_example: text.len() <= LARGEST_EXAMPLE && !text.trim().is_empty(),
        value: Some(Value::from(cleaned)),
        ..Sample::default()
    }
}

fn form_sample<'a>(
    media_type: &str,
    fields: impl Iterator<Item = (&'a Field, bool)>,
    scope: &Scope,
    secrets: &Secrets,
    findings: &mut Findings,
) -> Sample {
    let mut example = Map::new();
    let mut sample = Sample {
        media_type: media_type.to_owned(),
        keeps_example: true,
        ..Sample::default()
    };
    for (field, is_file) in fields.filter(|(field, _)| !field.name.is_empty()) {
        let name = secrets.clean_name(&filled(&field.name, scope));
        let value = if is_file {
            None
        } else {
            public_value(field, scope, secrets)
        };
        let is_secret = is_secret_name(&field.name);
        if !is_file && value.is_none() && !field.value.is_empty() && hides_secret(field, scope, secrets) {
            findings.secrets.push(name.clone());
        }
        if field.enabled {
            example.insert(name.clone(), json!(value.unwrap_or_default()));
        }
        sample.fields.push(FormField {
            name,
            description: field.description.as_deref().map(|text| secrets.clean(text)),
            is_file,
            is_secret,
        });
    }
    sample.value = Some(Value::Object(example));
    sample
}

pub(crate) fn public_value(field: &Field, scope: &Scope, secrets: &Secrets) -> Option<String> {
    if hides_secret(field, scope, secrets) {
        return None;
    }
    match scope.resolve(&field.value) {
        Lookup::Known(value) if !value.is_empty() => Some(value),
        _ => None,
    }
}

pub(crate) fn hides_secret(field: &Field, scope: &Scope, secrets: &Secrets) -> bool {
    if field.value.is_empty() {
        return false;
    }
    is_secret_name(&field.name)
        || match scope.resolve(&field.value) {
            Lookup::Known(value) => secrets.holds(&value),
            Lookup::Secret => true,
            Lookup::Missing => secrets.holds(&field.value),
        }
}

pub(crate) fn filled(text: &str, scope: &Scope) -> String {
    pieces(text)
        .into_iter()
        .map(|piece| match piece {
            Piece::Text(plain) => plain.to_owned(),
            Piece::Variable(name) => match scope.find(name) {
                Lookup::Known(value) => value,
                Lookup::Secret => String::new(),
                Lookup::Missing => json_text::placeholder(name),
            },
        })
        .collect()
}

fn note_secret_variables(text: &str, scope: &Scope, findings: &mut Findings) {
    for piece in pieces(text) {
        if let Piece::Variable(name) = piece
            && scope.find(name) == Lookup::Secret
        {
            findings.secrets.push(name.to_owned());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/convert/body.rs"]
mod tests;
