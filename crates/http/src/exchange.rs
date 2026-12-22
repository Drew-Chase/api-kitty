use std::time::Instant;

use reqwest::header::HeaderMap;
use reqwest::{Client, Method, Response};
use url::Url;

use crate::classify::{classify, host_and_port};
use crate::download::download_body;
use crate::headers::{request_headers, text_headers};
use crate::payload::attach_body;
use crate::redirect::{
    keeps_credentials, redirect_location, redirected_method, remove_body_headers, remove_credential_headers,
};
use crate::target::{append_query_auth, parse_target, redacted_url, remove_query_secrets};
use crate::{HttpError, HttpRequest, HttpResponse, RequestBody};

const MAX_REDIRECTS: usize = 10;

struct Hop {
    method: Method,
    url: Url,
    headers: HeaderMap,
    body: RequestBody,
    trusted: bool,
}

pub(crate) async fn exchange(client: &Client, request: HttpRequest) -> Result<HttpResponse, HttpError> {
    let started = Instant::now();
    let mut hop = first_hop(&request)?;
    for _ in 0..=MAX_REDIRECTS {
        let response = send_hop(client, &hop).await?;
        let next = match request.options.follow_redirects {
            true => redirect_location(&response, &hop.url)?,
            false => None,
        };
        match next {
            Some(location) => follow(&mut hop, &request, &response, location),
            None => return receive(response, &request, &hop.url, started).await,
        }
    }
    Err(HttpError::Other(format!(
        "the server redirected more than {MAX_REDIRECTS} times"
    )))
}

fn first_hop(request: &HttpRequest) -> Result<Hop, HttpError> {
    let mut target = parse_target(&request.url, &request.query)?;
    let headers = request_headers(request, target.url_credentials.as_ref())?;
    append_query_auth(&mut target.url, &request.auth);
    Ok(Hop {
        method: parse_method(&request.method)?,
        url: target.url,
        headers,
        body: request.body.clone(),
        trusted: true,
    })
}

fn parse_method(method: &str) -> Result<Method, HttpError> {
    Method::from_bytes(method.to_ascii_uppercase().as_bytes()).map_err(|_| HttpError::InvalidMethod(method.to_owned()))
}

async fn send_hop(client: &Client, hop: &Hop) -> Result<Response, HttpError> {
    let builder = client.request(hop.method.clone(), hop.url.clone());
    let builder = attach_body(builder, &hop.body).await?;
    tracing::debug!(
        method = %hop.method,
        destination = %host_and_port(&hop.url),
        "sending request"
    );
    builder
        .headers(hop.headers.clone())
        .send()
        .await
        .map_err(|error| classify(error, &hop.url))
}

fn follow(hop: &mut Hop, request: &HttpRequest, response: &Response, mut location: Url) {
    let method = redirected_method(response.status(), &hop.method);
    if method != hop.method {
        hop.method = method;
        hop.body = RequestBody::Empty;
        remove_body_headers(&mut hop.headers);
    }
    hop.trusted = hop.trusted && keeps_credentials(&hop.url, &location);
    if !hop.trusted {
        remove_credential_headers(&mut hop.headers, &request.auth);
        remove_query_secrets(&mut location, &request.auth);
    }
    hop.url = location;
}

async fn receive(
    response: Response,
    request: &HttpRequest,
    url: &Url,
    started: Instant,
) -> Result<HttpResponse, HttpError> {
    let status = response.status();
    let headers = text_headers(response.headers());
    let downloaded = download_body(response, request.options.max_body_bytes, url).await?;
    tracing::debug!(status = status.as_u16(), "received response");
    Ok(HttpResponse {
        status: status.as_u16(),
        reason: status.canonical_reason().unwrap_or_default().to_owned(),
        headers,
        body: downloaded.body,
        truncated: downloaded.truncated,
        elapsed: started.elapsed(),
        final_url: redacted_url(url, &request.auth),
    })
}

#[cfg(test)]
#[path = "../tests/exchange.rs"]
mod tests;
