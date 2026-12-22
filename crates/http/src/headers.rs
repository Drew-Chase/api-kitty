use std::collections::HashSet;

use reqwest::header::{
    ACCEPT, ACCEPT_ENCODING, AUTHORIZATION, CONTENT_TYPE, COOKIE, HeaderMap, HeaderName, HeaderValue, USER_AGENT,
};

use crate::auth::{authorization_value, cookie_header};
use crate::{Auth, HttpError, HttpRequest, RequestBody};

const DEFAULT_USER_AGENT: &str = concat!("api-kitten/", env!("CARGO_PKG_VERSION"));
const SUPPORTED_ENCODINGS: &str = "gzip, br, deflate";
const CREDENTIAL_NAME_HINTS: [&str; 12] = [
    "authorization",
    "authentication",
    "x-auth",
    "-auth",
    "cookie",
    "token",
    "secret",
    "session",
    "api-key",
    "apikey",
    "access-key",
    "subscription-key",
];

pub(crate) fn request_headers(request: &HttpRequest, url_credentials: Option<&Auth>) -> Result<HeaderMap, HttpError> {
    let mut headers = default_headers();
    add_content_type(&mut headers, &request.body)?;
    for auth in url_credentials.into_iter().chain(&request.auth) {
        add_auth_header(&mut headers, auth)?;
    }
    add_user_headers(&mut headers, &request.headers)?;
    add_cookies(&mut headers, &request.auth)?;
    if matches!(request.body, RequestBody::Multipart(_)) {
        headers.remove(CONTENT_TYPE);
    }
    Ok(headers)
}

fn default_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static(DEFAULT_USER_AGENT));
    headers.insert(ACCEPT, HeaderValue::from_static("*/*"));
    headers.insert(ACCEPT_ENCODING, HeaderValue::from_static(SUPPORTED_ENCODINGS));
    headers
}

pub(crate) fn body_content_type(body: &RequestBody) -> Option<&str> {
    match body {
        RequestBody::Empty | RequestBody::Multipart(_) => None,
        RequestBody::Text { content_type, .. } => {
            Some(content_type.as_str()).filter(|content_type| !content_type.is_empty())
        }
        RequestBody::Form(_) => Some("application/x-www-form-urlencoded"),
        RequestBody::File { content_type, .. } if content_type.is_empty() => Some("application/octet-stream"),
        RequestBody::File { content_type, .. } => Some(content_type),
    }
}

fn add_content_type(headers: &mut HeaderMap, body: &RequestBody) -> Result<(), HttpError> {
    if let Some(content_type) = body_content_type(body) {
        headers.insert(CONTENT_TYPE, header_value("Content-Type", content_type)?);
    }
    Ok(())
}

fn add_auth_header(headers: &mut HeaderMap, auth: &Auth) -> Result<(), HttpError> {
    if let Some(value) = authorization_value(auth) {
        headers.insert(AUTHORIZATION, secret_value("Authorization", &value)?);
    }
    if let Auth::Header { name, value } = auth {
        headers.insert(header_name(name)?, secret_value(name, value.expose())?);
    }
    Ok(())
}

fn add_user_headers(headers: &mut HeaderMap, user_headers: &[(String, String)]) -> Result<(), HttpError> {
    let mut overridden = HashSet::new();
    for (name, value) in user_headers {
        let header = header_name(name)?;
        let mut header_value = header_value(name, value)?;
        header_value.set_sensitive(is_credential_header(header.as_str()));
        if overridden.insert(header.clone()) {
            headers.insert(header, header_value);
        } else {
            headers.append(header, header_value);
        }
    }
    Ok(())
}

fn add_cookies(headers: &mut HeaderMap, auth: &[Auth]) -> Result<(), HttpError> {
    let Some(cookies) = cookie_header(auth)? else {
        return Ok(());
    };
    let mut combined: Vec<u8> = Vec::new();
    for existing in headers.get_all(COOKIE) {
        combined.extend_from_slice(existing.as_bytes());
        combined.extend_from_slice(b"; ");
    }
    combined.extend_from_slice(cookies.as_bytes());
    let mut value =
        HeaderValue::from_bytes(&combined).map_err(|_| HttpError::InvalidHeaderValue("Cookie".to_owned()))?;
    value.set_sensitive(true);
    headers.insert(COOKIE, value);
    Ok(())
}

fn header_name(name: &str) -> Result<HeaderName, HttpError> {
    HeaderName::from_bytes(name.as_bytes()).map_err(|_| {
        let shown = name.split(':').next().unwrap_or_default();
        HttpError::InvalidHeaderName(shown.to_owned())
    })
}

fn header_value(name: &str, value: &str) -> Result<HeaderValue, HttpError> {
    HeaderValue::from_bytes(value.as_bytes()).map_err(|_| HttpError::InvalidHeaderValue(name.to_owned()))
}

fn secret_value(name: &str, value: &str) -> Result<HeaderValue, HttpError> {
    let mut value = header_value(name, value)?;
    value.set_sensitive(true);
    Ok(value)
}

pub(crate) fn is_credential_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    CREDENTIAL_NAME_HINTS.iter().any(|hint| name.contains(hint))
}

pub(crate) fn redacted_headers(headers: &[(String, String)]) -> Vec<(&str, &str)> {
    headers
        .iter()
        .map(|(name, value)| {
            let shown = if is_credential_header(name) {
                "[hidden]"
            } else {
                value.as_str()
            };
            (name.as_str(), shown)
        })
        .collect()
}

pub(crate) fn text_headers(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| (name.as_str().to_owned(), decode_value(value.as_bytes())))
        .collect()
}

fn decode_value(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().copied().map(char::from).collect(),
    }
}

#[cfg(test)]
#[path = "../tests/headers.rs"]
mod tests;
