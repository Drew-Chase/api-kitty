use std::{collections::HashSet, sync::LazyLock};

use aho_corasick::{AhoCorasick, MatchKind};
use base64::{Engine, engine::general_purpose::STANDARD};
use regex::{Captures, Regex};
use serde_json::Value;

use super::{
    json_text,
    variables::{Piece, pieces},
};
use crate::collection::{Auth, AuthKind, Body, Collection, Field, Folder, Item, Request, Variable};

const EXTRA_NAME_HINTS: [&str; 8] = [
    "pwd",
    "passphrase",
    "passcode",
    "jwt",
    "bearer",
    "privatekey",
    "clientkey",
    "signingkey",
];
const ENCRYPTED_PREFIX: &str = "enc:insomnia:";
const SHORTEST_IN_TEXT: usize = 4;
const LONG_ENOUGH_ANYWHERE: usize = 12;
pub(crate) const REMOVED: &str = "[removed]";

static NAMED_VALUES: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"([\w.-]+)(["']?\s*[>=:]\s*["']?)([^<"'&\s;,]+)"#).ok());

pub(crate) fn is_secret_name(name: &str) -> bool {
    let letters = name.chars().filter(|character| character.is_alphanumeric());
    let plain = letters.collect::<String>().to_ascii_lowercase();
    kitten_http::is_credential_name(name) || EXTRA_NAME_HINTS.iter().any(|hint| plain.contains(hint))
}

pub(crate) fn is_encrypted(value: &str) -> bool {
    value.starts_with(ENCRYPTED_PREFIX)
}

pub(crate) fn is_secret_variable(variable: &Variable) -> bool {
    variable.secret || is_secret_name(&variable.name) || is_encrypted(&variable.value)
}

pub(crate) struct Secrets {
    pub names: HashSet<String>,
    finder: Option<AhoCorasick>,
}

impl Secrets {
    pub fn gather(collection: &Collection) -> Self {
        let mut gathering = Gathering::default();
        gathering.collection(collection);
        gathering.finish()
    }

    pub fn clean(&self, text: &str) -> String {
        self.replace(text, |start, end| {
            let long = end - start >= LONG_ENOUGH_ANYWHERE;
            long || stands_alone(text, start, end)
        })
    }

    pub fn clean_name(&self, text: &str) -> String {
        self.replace(text, |start, end| end - start >= LONG_ENOUGH_ANYWHERE)
    }

    pub fn clean_plain_text(&self, text: &str) -> String {
        let cleaned = self.clean(text);
        let Some(pattern) = NAMED_VALUES.as_ref() else {
            return cleaned;
        };
        let replaced = pattern.replace_all(&cleaned, |found: &Captures| {
            if is_secret_name(&found[1]) {
                format!("{}{}", &found[1], &found[2])
            } else {
                found[0].to_owned()
            }
        });
        replaced.into_owned()
    }

    pub fn holds(&self, text: &str) -> bool {
        self.clean(text) != text
    }

    fn replace(&self, text: &str, applies: impl Fn(usize, usize) -> bool) -> String {
        let Some(finder) = &self.finder else {
            return text.to_owned();
        };
        let mut cleaned = String::with_capacity(text.len());
        let mut kept_to = 0;
        for found in finder.find_iter(text) {
            if applies(found.start(), found.end()) {
                cleaned.push_str(&text[kept_to..found.start()]);
                cleaned.push_str(REMOVED);
                kept_to = found.end();
            }
        }
        cleaned.push_str(&text[kept_to..]);
        cleaned
    }

    pub fn clean_json(&self, value: &mut Value, removed: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                for (name, field) in fields {
                    if is_secret_name(name) && empty_scalars(field) {
                        removed.push(name.clone());
                    } else {
                        self.clean_json(field, removed);
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.clean_json(item, removed);
                }
            }
            Value::String(text) => {
                if is_encrypted(text) {
                    text.clear();
                } else {
                    *text = self.clean(text);
                }
            }
            _ => {}
        }
    }
}

fn empty_scalars(value: &mut Value) -> bool {
    match value {
        Value::String(text) if !text.is_empty() => text.clear(),
        Value::Number(_) => *value = Value::from(0),
        Value::Array(items) if !items.is_empty() && items.iter().all(|item| item.is_string() || item.is_number()) => {
            for item in items {
                empty_scalars(item);
            }
        }
        _ => return false,
    }
    true
}

fn stands_alone(text: &str, start: usize, end: usize) -> bool {
    let is_word = |character: Option<char>| character.is_some_and(char::is_alphanumeric);
    !is_word(text[..start].chars().next_back()) && !is_word(text[end..].chars().next())
}

#[derive(Default)]
struct Gathering<'a> {
    names: HashSet<String>,
    values: HashSet<String>,
    variables: Vec<&'a Variable>,
}

impl<'a> Gathering<'a> {
    fn collection(&mut self, collection: &'a Collection) {
        self.auth(&collection.auth);
        self.fields(&collection.headers);
        self.variables(&collection.variables);
        for environment in &collection.environments {
            self.variables(&environment.variables);
        }
        self.items(&collection.items);
    }

    fn items(&mut self, items: &'a [Item]) {
        for item in items {
            match item {
                Item::Folder(folder) => self.folder(folder),
                Item::Request(request) => self.request(request),
            }
        }
    }

    fn folder(&mut self, folder: &'a Folder) {
        self.auth(&folder.auth);
        self.fields(&folder.headers);
        self.variables(&folder.variables);
        self.items(&folder.items);
    }

    fn request(&mut self, request: &'a Request) {
        self.auth(&request.auth);
        self.variables(&request.variables);
        self.url(&request.url);
        for fields in [&request.path_values, &request.query, &request.headers] {
            self.fields(fields);
        }
        match &request.body {
            Body::Json(text) => self.json(text),
            Body::GraphQl { variables, .. } => self.json(variables),
            Body::Form(fields) => self.fields(fields),
            Body::Multipart(parts) => parts.iter().for_each(|part| self.field(&part.field)),
            Body::None | Body::Text { .. } | Body::File { .. } => {}
        }
        for response in &request.responses {
            self.json(&response.body);
        }
    }

    fn auth(&mut self, auth: &Auth) {
        for secret in &auth.secrets {
            self.secret(secret);
        }
        if let (AuthKind::Basic, [password]) = (&auth.kind, auth.secrets.as_slice()) {
            self.values
                .insert(STANDARD.encode(format!("{}:{password}", auth.username)));
        }
    }

    fn fields(&mut self, fields: &[Field]) {
        fields.iter().for_each(|field| self.field(field));
    }

    fn field(&mut self, field: &Field) {
        if is_secret_name(&field.name) || is_encrypted(&field.value) {
            self.secret(&field.value);
        }
    }

    fn variables(&mut self, variables: &'a [Variable]) {
        for variable in variables {
            if is_secret_variable(variable) {
                self.names.insert(variable.name.clone());
            }
            self.variables.push(variable);
        }
    }

    fn url(&mut self, url: &str) {
        if let Some((_, credentials)) = split_credentials(url) {
            let password = credentials
                .split_once(':')
                .map_or(credentials, |(_, password)| password);
            self.secret(password);
        }
        let query = url.split_once('?').map_or("", |(_, query)| query);
        for pair in query.split('#').next().unwrap_or_default().split('&') {
            if let Some((name, value)) = pair.split_once('=')
                && is_secret_name(name)
            {
                self.secret(value);
            }
        }
    }

    fn json(&mut self, text: &str) {
        let Some(value) = json_text::read_keeping_variables(text) else {
            return;
        };
        if super::schema::depth(&value) <= super::schema::MAX_DEPTH {
            self.json_value(&value, false);
        }
    }

    fn json_value(&mut self, value: &Value, is_secret: bool) {
        match value {
            Value::Object(fields) => {
                for (name, field) in fields {
                    self.json_value(field, is_secret_name(name) && !field.is_object());
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.json_value(item, is_secret && !item.is_object());
                }
            }
            Value::String(text) if is_secret => self.secret(text),
            _ => {}
        }
    }

    fn secret(&mut self, text: &str) {
        let bare = without_scheme(text.trim());
        for piece in pieces(bare) {
            match piece {
                Piece::Variable(name) => {
                    self.names.insert(name.to_owned());
                }
                Piece::Text(plain) if plain.len() >= SHORTEST_IN_TEXT && (plain == bare || plain.len() >= 8) => {
                    self.values.insert(plain.to_owned());
                }
                Piece::Text(_) => {}
            }
        }
    }

    fn finish(mut self) -> Secrets {
        loop {
            let known = self.names.len();
            let variables = std::mem::take(&mut self.variables);
            for variable in &variables {
                if self.names.contains(&variable.name) {
                    self.secret(&variable.value);
                }
            }
            self.variables = variables;
            if self.names.len() == known {
                break;
            }
        }
        let mut values: HashSet<String> = HashSet::new();
        for value in self.values {
            let quoted = Value::from(value.as_str()).to_string();
            values.insert(quoted[1..quoted.len() - 1].to_owned());
            values.insert(percent_encoded(&value));
            values.insert(value);
        }
        let mut values: Vec<String> = values.into_iter().collect();
        values.sort();
        let finder = AhoCorasick::builder()
            .match_kind(MatchKind::LeftmostLongest)
            .build(&values)
            .ok()
            .filter(|_| !values.is_empty());
        Secrets {
            names: self.names,
            finder,
        }
    }
}

fn without_scheme(text: &str) -> &str {
    ["Bearer ", "bearer ", "Basic ", "basic ", "Token ", "token "]
        .iter()
        .find_map(|scheme| text.strip_prefix(scheme))
        .unwrap_or(text)
        .trim()
}

fn percent_encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(byte).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

pub(crate) fn split_credentials(url: &str) -> Option<(usize, &str)> {
    let start = url.find("://")? + 3;
    let authority = url[start..].split(['/', '?', '#']).next()?;
    let end = authority.rfind('@')?;
    Some((start, &authority[..end]))
}

#[cfg(test)]
#[path = "../../tests/convert/secrets.rs"]
mod tests;
