use kitten_http::{HttpError, fill_path};
use kitten_spec::{Operation, Parameter, ParameterLocation, SecurityKind, SecurityRequirement, SecurityScheme};
use serde_json::Value;

use crate::request::RequestDraft;

const HIDDEN: &str = "••••";
const LONGEST_TITLE: usize = 80;

pub(super) fn title(operation: Option<&Operation>, path: &str) -> String {
    let summary = operation.and_then(|operation| operation.summary.as_deref());
    let title = summary.map(str::trim).filter(|summary| !summary.is_empty());
    let title = title.unwrap_or(path);
    match title.char_indices().nth(LONGEST_TITLE) {
        Some((end, _)) => format!("{}...", &title[..end]),
        None => title.to_owned(),
    }
}

pub(super) struct MissingPathValues {
    pub to_fill: Vec<String>,
    pub not_described: Vec<String>,
}

impl MissingPathValues {
    pub fn of(operation: &Operation, draft: &RequestDraft) -> Self {
        let filled = path_parameters(draft).map(|(name, value, _)| (name.to_owned(), value.to_owned()));
        let missing = match fill_path(&operation.path, &filled.collect::<Vec<_>>()) {
            Err(HttpError::MissingPathValues(names)) => names,
            _ => Vec::new(),
        };
        let is_described = |name: &String| draft.parameter(ParameterLocation::Path, name).is_some();
        let (to_fill, not_described) = missing.into_iter().partition(is_described);
        Self { to_fill, not_described }
    }

    pub fn is_empty(&self) -> bool {
        self.to_fill.is_empty() && self.not_described.is_empty()
    }

    pub fn message(&self) -> String {
        if self.to_fill.is_empty() {
            let names = joined(&self.not_described);
            return format!("The path uses {names}, but the spec has no path parameter with that name.");
        }
        format!("Fill in {} to send this request.", joined(&self.to_fill))
    }
}

fn joined(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

fn path_parameters(draft: &RequestDraft) -> impl Iterator<Item = (&str, &str, bool)> {
    let parameters = draft.parameters.iter();
    let used = parameters.filter(|parameter| parameter.location == ParameterLocation::Path && parameter.enabled);
    used.map(|parameter| (parameter.name.as_str(), parameter.value.as_str(), parameter.sensitive))
}

pub(super) fn shown_path(path: &str, draft: Option<&RequestDraft>) -> String {
    let values = draft.into_iter().flat_map(path_parameters);
    let filled = values.filter(|(_, value, _)| !value.is_empty());
    filled.fold(path.to_owned(), |shown, (name, value, sensitive)| {
        let value = if sensitive { HIDDEN } else { value };
        shown.replace(&format!("{{{name}}}"), value)
    })
}

pub(super) fn is_missing(parameter: &Parameter, draft: &RequestDraft) -> bool {
    let sent = draft.parameter(parameter.location, &parameter.name);
    parameter.required && sent.is_none_or(|sent| !sent.enabled || sent.value.is_empty())
}

pub(super) fn known_values(schema: &Value) -> Vec<String> {
    const LONGEST_MENU: usize = 50;
    if let Some(Value::Array(values)) = schema.get("enum") {
        let texts = values.iter().filter_map(|value| match value {
            Value::String(text) => Some(text.clone()),
            Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
            _ => None,
        });
        return texts.take(LONGEST_MENU).collect();
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("boolean") => vec!["true".to_owned(), "false".to_owned()],
        _ => Vec::new(),
    }
}

pub(super) fn readable_name(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut follows_lowercase = false;
    let mut starts_word = true;
    for character in name.chars() {
        if matches!(character, '_' | '-' | ' ') {
            starts_word = true;
            continue;
        }
        if starts_word || (character.is_uppercase() && follows_lowercase) {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.push(character);
        }
        starts_word = false;
        follows_lowercase = character.is_lowercase();
    }
    let sentence = words.iter().enumerate().map(|(index, word)| sentence_word(index, word));
    sentence.collect::<Vec<_>>().join(" ")
}

fn sentence_word(index: usize, word: &str) -> String {
    let is_acronym = word.chars().count() > 1 && !word.chars().any(char::is_lowercase);
    let mut letters = word.chars();
    match letters.next() {
        Some(first) if index == 0 => first.to_uppercase().chain(letters).collect(),
        Some(_) if !is_acronym => word.to_lowercase(),
        _ => word.to_owned(),
    }
}

pub(super) fn requirement_label(requirement: &[SecurityRequirement]) -> String {
    if requirement.is_empty() {
        return "No auth".to_owned();
    }
    let names: Vec<_> = requirement.iter().map(|needed| needed.scheme.as_str()).collect();
    names.join(" + ")
}

pub(super) fn chosen_requirement(operation: &Operation, choice: usize) -> Option<(usize, &[SecurityRequirement])> {
    let index = if choice < operation.security.len() { choice } else { 0 };
    let requirement = operation.security.get(index)?;
    Some((index, requirement))
}

pub(super) fn scheme_kind(kind: &SecurityKind) -> String {
    match kind {
        SecurityKind::ApiKey { location, .. } => format!("API key in {}", location.key()),
        SecurityKind::Basic => "HTTP basic".to_owned(),
        SecurityKind::Bearer { .. } => "HTTP bearer".to_owned(),
        SecurityKind::OAuth2 => "OAuth 2".to_owned(),
        SecurityKind::OpenIdConnect { .. } => "OpenID Connect".to_owned(),
        SecurityKind::Other(name) => name.clone(),
    }
}

pub(super) fn auth_header(scheme: &SecurityScheme) -> Option<String> {
    match &scheme.kind {
        SecurityKind::ApiKey { location, name } => match location {
            ParameterLocation::Header => Some(name.clone()),
            ParameterLocation::Cookie => Some("Cookie".to_owned()),
            _ => None,
        },
        SecurityKind::Other(_) => None,
        _ => Some("Authorization".to_owned()),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/request/summary.rs"]
mod tests;
