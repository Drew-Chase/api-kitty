pub(crate) use kitten_http::is_credential_name as is_sensitive_name;
use kitten_http::{Auth, Secret, fill_path};
use kitten_spec::{Document, Operation};
use serde_json::{Map, Value};
use url::Url;

use super::auth::encoded_login;
use super::build::shown_path;
use super::{BodyDraft, FieldDraft, FormFieldDraft, FormValue, ParameterDraft, RequestDraft};

pub(super) const HIDDEN: &str = "hidden";
const SLASHES: [char; 2] = ['/', '\\'];
const DISTINCTIVE_LENGTH: usize = 4;
const DISTINCTIVE_WORD_LENGTH: usize = 8;

pub(crate) fn without_credentials(url: &str) -> String {
    let shown = without_user_info(url);
    match Url::parse(&shown) {
        Ok(mut parsed) if !parsed.username().is_empty() || parsed.password().is_some() => {
            let _ = parsed.set_username("");
            let _ = parsed.set_password(None);
            parsed.to_string()
        }
        _ => shown,
    }
}

pub(super) fn without_query_secrets(url: &str) -> String {
    let (address, fragment) = url.split_at(url.find('#').unwrap_or(url.len()));
    let Some((before, query)) = address.split_once('?') else {
        return url.to_owned();
    };
    let kept = query.split('&').map(|pair| {
        let (name, _) = pair.split_once('=').unwrap_or((pair, ""));
        let plain = url::form_urlencoded::parse(name.as_bytes()).next();
        match plain.is_some_and(|(plain, _)| is_sensitive_name(&plain)) {
            true => format!("{name}="),
            false => pair.to_owned(),
        }
    });
    format!("{before}?{}{fragment}", kept.collect::<Vec<_>>().join("&"))
}

fn without_user_info(url: &str) -> String {
    let after_scheme = url
        .find(':')
        .filter(|colon| url[colon + 1..].starts_with(SLASHES))
        .map_or(0, |colon| colon + 1);
    let start = url.len() - url[after_scheme..].trim_start_matches(SLASHES).len();
    let (before, rest) = url.split_at(start);
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let at = match authority.rfind('@') {
        None if has_part_of_a_password(authority) => rest.rfind('@'),
        found => found,
    };
    match at {
        Some(at) => format!("{before}{}", &rest[at + 1..]),
        None => url.to_owned(),
    }
}

fn has_part_of_a_password(authority: &str) -> bool {
    let after_colon = authority.rsplit_once(':').map(|(_, after)| after).unwrap_or_default();
    let is_port = after_colon.chars().all(|character| character.is_ascii_digit());
    !is_port && !authority.starts_with('[') && !authority.contains('{')
}

#[derive(Clone, Default)]
pub(crate) struct Redactor {
    forms: Vec<String>,
}

pub(crate) struct Redacted {
    pub draft: RequestDraft,
    pub hides_values: bool,
}

impl Redactor {
    pub fn new<'a>(secrets: impl IntoIterator<Item = &'a Secret>) -> Self {
        let forms = secrets.into_iter().flat_map(|secret| written_forms(secret.expose()));
        Self::from_forms(forms.collect())
    }

    pub fn and_auth(self, auth: &[Auth]) -> Self {
        let added = auth.iter().flat_map(auth_forms);
        Self::from_forms(self.forms.into_iter().chain(added).collect())
    }

    fn from_forms(mut forms: Vec<String>) -> Self {
        forms.retain(|form| !form.is_empty());
        forms.sort_by_key(|form| std::cmp::Reverse(form.len()));
        forms.dedup();
        Self { forms }
    }

    pub fn hide(&self, text: &str) -> String {
        self.replace(text, HIDDEN)
    }

    pub(super) fn replace(&self, text: &str, replacement: &str) -> String {
        let mut shown = text.to_owned();
        for form in &self.forms {
            if !shown.contains(form) {
                continue;
            }
            shown = match is_distinctive(form) {
                true => shown.replace(form, replacement),
                false => replace_standalone(&shown, form, replacement),
            };
        }
        shown
    }

    pub fn hide_in_text(&self, text: &str) -> String {
        match is_sensitive_name(text) {
            true => HIDDEN.to_owned(),
            false => self.hide(text),
        }
    }

    pub fn hide_in_value(&self, value: &mut Value) -> bool {
        let named = replace_sensitive_entries(value, HIDDEN);
        self.hide_known(value) | named
    }

    fn hide_known(&self, value: &mut Value) -> bool {
        match value {
            Value::String(text) => {
                let shown = self.hide(text);
                let changed = shown != *text;
                *text = shown;
                changed
            }
            Value::Array(items) => {
                let hidden = items.iter_mut().map(|item| self.hide_known(item));
                hidden.fold(false, |any, changed| any | changed)
            }
            Value::Object(entries) => {
                let hidden = entries.iter_mut().map(|(_, entry)| self.hide_known(entry));
                let changed = hidden.fold(false, |any, changed| any | changed);
                self.hide_in_keys(entries) | changed
            }
            Value::Number(number) => {
                let written = number.to_string();
                let changed = self.hide(&written) != written;
                if changed {
                    *value = Value::String(HIDDEN.to_owned());
                }
                changed
            }
            Value::Null | Value::Bool(_) => false,
        }
    }

    fn hide_in_keys(&self, entries: &mut Map<String, Value>) -> bool {
        if entries.keys().all(|key| self.hide(key) == *key) {
            return false;
        }
        for (key, entry) in std::mem::take(entries) {
            let key = unused_key(entries, self.hide(&key));
            entries.insert(key, entry);
        }
        true
    }

    pub fn path(&self, spec: &Document, operation: &Operation, draft: &RequestDraft) -> String {
        let mut shown = draft.clone();
        for parameter in shown.parameters.iter_mut().filter(|parameter| is_secret(parameter)) {
            parameter.value = HIDDEN.to_owned();
        }
        for field in shown
            .extra_query
            .iter_mut()
            .filter(|field| is_sensitive_name(&field.name))
        {
            field.value = HIDDEN.to_owned();
        }
        self.hide(&shown_path(spec, operation, &shown))
    }

    pub fn draft(&self, draft: &RequestDraft) -> Redacted {
        let mut cleaner = Cleaner {
            redactor: self,
            hides_values: false,
        };
        let draft = cleaner.draft(draft);
        Redacted {
            draft,
            hides_values: cleaner.hides_values,
        }
    }
}

struct Cleaner<'a> {
    redactor: &'a Redactor,
    hides_values: bool,
}

impl Cleaner<'_> {
    fn draft(&mut self, draft: &RequestDraft) -> RequestDraft {
        RequestDraft {
            parameters: draft
                .parameters
                .iter()
                .map(|parameter| self.parameter(parameter))
                .collect(),
            extra_query: draft.extra_query.iter().map(|field| self.field(field)).collect(),
            headers: draft.headers.iter().map(|field| self.field(field)).collect(),
            body: self.body(&draft.body),
            security_choice: draft.security_choice,
        }
    }

    fn parameter(&mut self, parameter: &ParameterDraft) -> ParameterDraft {
        ParameterDraft {
            value: self.value(&parameter.value, is_secret(parameter)),
            ..parameter.clone()
        }
    }

    fn field(&mut self, field: &FieldDraft) -> FieldDraft {
        FieldDraft {
            value: self.value(&field.value, is_sensitive_name(&field.name)),
            ..field.clone()
        }
    }

    fn body(&mut self, body: &BodyDraft) -> BodyDraft {
        BodyDraft {
            content_type: body.content_type.clone(),
            left_out: body.left_out,
            text: self.body_text(&body.text),
            fields: body.fields.iter().map(|field| self.form_field(field)).collect(),
            file: body.file.clone(),
        }
    }

    fn form_field(&mut self, field: &FormFieldDraft) -> FormFieldDraft {
        let value = match &field.value {
            FormValue::Text(text) => FormValue::Text(self.value(text, is_sensitive_name(&field.name))),
            FormValue::File(path) => FormValue::File(path.clone()),
        };
        FormFieldDraft { value, ..field.clone() }
    }

    fn value(&mut self, value: &str, is_secret: bool) -> String {
        let kept = if is_secret {
            String::new()
        } else {
            self.redactor.replace(value, "")
        };
        self.hides_values |= kept != value;
        kept
    }

    fn body_text(&mut self, text: &str) -> String {
        let text = self.value(text, false);
        if !is_sensitive_name(&text) {
            return text;
        }
        let Ok(mut value) = serde_json::from_str::<Value>(&text) else {
            self.hides_values = true;
            return String::new();
        };
        if !replace_sensitive_entries(&mut value, "") {
            return text;
        }
        self.hides_values = true;
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }
}

fn unused_key(entries: &Map<String, Value>, wanted: String) -> String {
    let mut key = wanted.clone();
    let mut number = 1;
    while entries.contains_key(&key) {
        number += 1;
        key = format!("{wanted} {number}");
    }
    key
}

fn is_distinctive(form: &str) -> bool {
    let is_word = form.bytes().all(|byte| byte.is_ascii_alphabetic());
    let is_number = form.bytes().all(|byte| byte.is_ascii_digit());
    let needed = match is_word || is_number {
        true => DISTINCTIVE_WORD_LENGTH,
        false => DISTINCTIVE_LENGTH,
    };
    form.chars().count() >= needed
}

fn replace_standalone(text: &str, form: &str, replacement: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut copied = 0;
    for (start, _) in text.match_indices(form) {
        let end = start + form.len();
        let goes_on = text.as_bytes().get(end).is_some_and(u8::is_ascii_alphanumeric);
        if goes_on || ends_inside_a_word(&text.as_bytes()[..start]) {
            continue;
        }
        shown.push_str(&text[copied..start]);
        shown.push_str(replacement);
        copied = end;
    }
    shown.push_str(&text[copied..]);
    shown
}

fn ends_inside_a_word(before: &[u8]) -> bool {
    let ends_with_escape = match before {
        [.., b'\\', _] => true,
        [.., b'%', high, low] => is_hex(&[*high, *low]),
        [.., b'\\', b'u', first, second, third, fourth] => is_hex(&[*first, *second, *third, *fourth]),
        _ => false,
    };
    before.last().is_some_and(u8::is_ascii_alphanumeric) && !ends_with_escape
}

fn is_hex(digits: &[u8]) -> bool {
    digits.iter().all(u8::is_ascii_hexdigit)
}

fn is_secret(parameter: &ParameterDraft) -> bool {
    parameter.sensitive || is_sensitive_name(&parameter.name)
}

fn replace_sensitive_entries(value: &mut Value, replacement: &str) -> bool {
    let mut replaced = false;
    match value {
        Value::Array(items) => {
            for item in items {
                replaced |= replace_sensitive_entries(item, replacement);
            }
        }
        Value::Object(entries) => {
            for (name, entry) in entries.iter_mut() {
                if !is_sensitive_name(name) {
                    replaced |= replace_sensitive_entries(entry, replacement);
                } else if !entry.is_null() && *entry != "" && entry != replacement {
                    *entry = Value::String(replacement.to_owned());
                    replaced = true;
                }
            }
        }
        _ => {}
    }
    replaced
}

fn auth_forms(auth: &Auth) -> Vec<String> {
    match auth {
        Auth::Basic { username, password } => {
            let mut forms = written_forms(encoded_login(username, password).expose());
            let secret = if password.is_empty() { username } else { password };
            forms.extend(written_forms(secret.expose()));
            forms
        }
        Auth::Bearer(value) | Auth::Header { value, .. } | Auth::Query { value, .. } | Auth::Cookie { value, .. } => {
            written_forms(value.expose())
        }
    }
}

fn written_forms(secret: &str) -> Vec<String> {
    let form_encoded = url::form_urlencoded::byte_serialize(secret.as_bytes()).collect();
    let path_encoded = fill_path("{value}", &[("value".to_owned(), secret.to_owned())]).unwrap_or_default();
    let json = serde_json::to_string(secret).unwrap_or_default();
    let json = json.strip_prefix('"').and_then(|json| json.strip_suffix('"'));
    let json = json.unwrap_or_default().to_owned();
    vec![secret.to_owned(), form_encoded, path_encoded, json]
}

#[cfg(test)]
#[path = "../../tests/request/redact.rs"]
mod tests;
