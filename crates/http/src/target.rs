use percent_encoding::percent_decode_str;
use url::Url;

use crate::{Auth, HttpError, Secret};

const HIDDEN_QUERY_VALUE: &str = "hidden";

pub(crate) struct Target {
    pub url: Url,
    pub url_credentials: Option<Auth>,
}

pub(crate) fn parse_target(text: &str, query: &[(String, String)]) -> Result<Target, HttpError> {
    let mut url = parse_web_url(text.trim())?;
    url.set_fragment(None);
    let url_credentials = take_credentials(&mut url);
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    Ok(Target { url, url_credentials })
}

pub(crate) fn parse_web_url(text: &str) -> Result<Url, HttpError> {
    let url = Url::parse(text)
        .map_err(|error| HttpError::InvalidUrl(format!("{error}; start it with http:// or https://")))?;
    ensure_web_url(url)
}

pub(crate) fn ensure_web_url(url: Url) -> Result<Url, HttpError> {
    let is_web = matches!(url.scheme(), "http" | "https") && url.has_host();
    if is_web {
        Ok(url)
    } else {
        Err(HttpError::InvalidUrl(
            "only http and https addresses can be sent; start it with http:// or https://".to_owned(),
        ))
    }
}

fn take_credentials(url: &mut Url) -> Option<Auth> {
    if url.username().is_empty() && url.password().is_none() {
        return None;
    }
    let username = decode_credential(url.username());
    let password = decode_credential(url.password().unwrap_or_default());
    strip_credentials(url);
    Some(Auth::Basic { username, password })
}

pub(crate) fn strip_credentials(url: &mut Url) {
    let _ = url.set_username("");
    let _ = url.set_password(None);
}

fn decode_credential(encoded: &str) -> Secret {
    Secret::new(percent_decode_str(encoded).decode_utf8_lossy())
}

pub(crate) fn append_query_auth(url: &mut Url, auth: &[Auth]) {
    for entry in auth {
        if let Auth::Query { name, value } = entry {
            url.query_pairs_mut().append_pair(name, value.expose());
        }
    }
}

pub(crate) fn redacted_url(url: &Url, auth: &[Auth]) -> String {
    let mut shown = url.clone();
    strip_credentials(&mut shown);
    rewrite_query(&mut shown, |name, _| {
        is_query_auth_name(auth, name).then(|| {
            let encoded_name: String = url::form_urlencoded::byte_serialize(name.as_bytes()).collect();
            Some(format!("{encoded_name}={HIDDEN_QUERY_VALUE}"))
        })
    });
    shown.to_string()
}

pub(crate) fn remove_query_secrets(url: &mut Url, auth: &[Auth]) {
    rewrite_query(url, |_, value| is_query_secret(auth, value).then_some(None));
}

fn rewrite_query(url: &mut Url, replace: impl Fn(&str, &str) -> Option<Option<String>>) {
    let Some(query) = url.query() else {
        return;
    };
    let segments: Vec<String> = query
        .split('&')
        .filter_map(|segment| {
            let (name, value) = url::form_urlencoded::parse(segment.as_bytes())
                .next()
                .unwrap_or_default();
            replace(&name, &value).unwrap_or_else(|| Some(segment.to_owned()))
        })
        .collect();
    let rewritten = segments.join("&");
    url.set_query((!rewritten.is_empty()).then_some(rewritten.as_str()));
}

fn is_query_auth_name(auth: &[Auth], candidate: &str) -> bool {
    auth.iter()
        .any(|entry| matches!(entry, Auth::Query { name, .. } if name == candidate))
}

fn is_query_secret(auth: &[Auth], candidate: &str) -> bool {
    auth.iter()
        .any(|entry| matches!(entry, Auth::Query { value, .. } if !value.is_empty() && value.expose() == candidate))
}

#[cfg(test)]
#[path = "../tests/target.rs"]
mod tests;
