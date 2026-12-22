use reqwest::header::{
    CONTENT_ENCODING, CONTENT_LANGUAGE, CONTENT_LENGTH, CONTENT_LOCATION, CONTENT_TYPE, HOST, HeaderMap, HeaderName,
    LOCATION, TRANSFER_ENCODING,
};
use reqwest::{Method, Response, StatusCode};
use url::Url;

use crate::headers::is_credential_header;
use crate::target::ensure_web_url;
use crate::{Auth, HttpError};

pub(crate) fn redirect_location(response: &Response, from: &Url) -> Result<Option<Url>, HttpError> {
    if !is_redirect(response.status()) {
        return Ok(None);
    }
    let Some(location) = response.headers().get(LOCATION) else {
        return Ok(None);
    };
    let unusable = || HttpError::InvalidUrl("the server redirected to an unusable address".into());
    let location = std::str::from_utf8(location.as_bytes()).map_err(|_| unusable())?;
    let next = from.join(location).map_err(|_| unusable())?;
    ensure_web_url(next).map(Some)
}

fn is_redirect(status: StatusCode) -> bool {
    matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308)
}

pub(crate) fn redirected_method(status: StatusCode, method: &Method) -> Method {
    let becomes_get = match status.as_u16() {
        303 => *method != Method::HEAD,
        301 | 302 => *method == Method::POST,
        _ => false,
    };
    if becomes_get { Method::GET } else { method.clone() }
}

pub(crate) fn keeps_credentials(from: &Url, to: &Url) -> bool {
    let same_origin = from.scheme() == to.scheme()
        && from.host() == to.host()
        && from.port_or_known_default() == to.port_or_known_default();
    let upgraded_to_tls = from.scheme() == "http"
        && to.scheme() == "https"
        && from.host() == to.host()
        && from.port().is_none()
        && to.port().is_none();
    same_origin || upgraded_to_tls
}

pub(crate) fn remove_credential_headers(headers: &mut HeaderMap, auth: &[Auth]) {
    let auth_names = auth.iter().filter_map(|entry| match entry {
        Auth::Header { name, .. } => HeaderName::from_bytes(name.as_bytes()).ok(),
        _ => None,
    });
    let credential_names: Vec<HeaderName> = headers
        .keys()
        .filter(|name| is_credential_header(name.as_str()))
        .cloned()
        .chain(auth_names)
        .chain([HOST])
        .collect();
    for name in credential_names {
        headers.remove(name);
    }
}

pub(crate) fn remove_body_headers(headers: &mut HeaderMap) {
    for name in [
        CONTENT_TYPE,
        CONTENT_LENGTH,
        CONTENT_ENCODING,
        CONTENT_LANGUAGE,
        CONTENT_LOCATION,
        TRANSFER_ENCODING,
    ] {
        headers.remove(name);
    }
}

#[cfg(test)]
#[path = "../tests/redirect.rs"]
mod tests;
