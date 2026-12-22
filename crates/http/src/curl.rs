use std::path::Path;

use url::form_urlencoded::byte_serialize;

use crate::headers::{body_content_type, is_credential_header};
use crate::payload::encode_form;
use crate::target::{Target, parse_target};
use crate::{Auth, HttpRequest, Part, PartValue, RequestBody};

const LINE_BREAK: &str = " \\\n  ";

pub fn to_curl(request: &HttpRequest) -> String {
    let (url, url_credentials) = match parse_target(&request.url, &request.query) {
        Ok(Target { url, url_credentials }) => (url.to_string(), url_credentials),
        Err(_) => (unparsed_url(request), None),
    };
    let auth: Vec<&Auth> = url_credentials.iter().chain(&request.auth).collect();
    let url = with_query_placeholders(url, &auth);
    let mut arguments = vec![format!("curl {}", url_argument(&url))];
    arguments.extend(option_arguments(request, &url));
    arguments.extend(auth_arguments(&auth));
    arguments.extend(header_arguments(request));
    arguments.extend(body_arguments(&request.body));
    arguments.join(LINE_BREAK)
}

fn unparsed_url(request: &HttpRequest) -> String {
    let mut url = without_user_info(&request.url);
    if !request.query.is_empty() {
        url.push(query_separator(&url));
        url.push_str(&encode_form(&request.query));
    }
    url
}

fn without_user_info(url: &str) -> String {
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (format!("{scheme}://"), rest),
        None => (String::new(), url),
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{scheme}{}", &rest[at + 1..]),
        None => url.to_owned(),
    }
}

fn query_separator(url: &str) -> char {
    if url.contains('?') { '&' } else { '?' }
}

fn with_query_placeholders(mut url: String, auth: &[&Auth]) -> String {
    for entry in auth {
        if let Auth::Query { name, .. } = entry {
            let separator = query_separator(&url);
            let encoded: String = byte_serialize(name.as_bytes()).collect();
            url.push_str(&format!("{separator}{encoded}=<{name}>"));
        }
    }
    url
}

fn url_argument(url: &str) -> String {
    if url.starts_with('-') {
        format!("--url {}", quote(url))
    } else {
        quote(url)
    }
}

fn option_arguments(request: &HttpRequest, url: &str) -> Vec<String> {
    let mut arguments = Vec::new();
    arguments.extend(method_argument(&request.method, &request.body));
    if url.contains(['[', ']', '{', '}']) {
        arguments.push("--globoff".to_owned());
    }
    if request.options.follow_redirects {
        arguments.push("--location".to_owned());
    }
    if !request.options.verify_tls {
        arguments.push("--insecure".to_owned());
    }
    arguments.push("--compressed".to_owned());
    arguments.push(format!("--max-time {}", request.options.timeout.as_secs_f64()));
    arguments
}

fn method_argument(method: &str, body: &RequestBody) -> Option<String> {
    let method = method.to_ascii_uppercase();
    let has_body = !matches!(body, RequestBody::Empty);
    match method.as_str() {
        "GET" if !has_body => None,
        "POST" if has_body => None,
        "HEAD" => Some("--head".to_owned()),
        _ => Some(format!("--request {}", quote(&method))),
    }
}

fn auth_arguments(auth: &[&Auth]) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut cookies = Vec::new();
    for entry in auth {
        match entry {
            Auth::Basic { .. } => {
                arguments.push(format!("--user {}", quote("<username>:<password>")));
            }
            Auth::Bearer(_) => arguments.push(header("Authorization", "Bearer <token>")),
            Auth::Header { name, .. } => arguments.push(header(name, &format!("<{name}>"))),
            Auth::Cookie { name, .. } => cookies.push(format!("{name}=<{name}>")),
            Auth::Query { .. } => {}
        }
    }
    if !cookies.is_empty() {
        arguments.push(format!("--cookie {}", quote(&cookies.join("; "))));
    }
    arguments
}

fn header_arguments(request: &HttpRequest) -> Vec<String> {
    let is_multipart = matches!(request.body, RequestBody::Multipart(_));
    let has_header = |wanted: &str| {
        request
            .headers
            .iter()
            .any(|(name, _)| name.eq_ignore_ascii_case(wanted))
    };
    let mut arguments = Vec::new();
    if !has_header("content-type") {
        match body_content_type(&request.body) {
            Some(content_type) => arguments.push(header("Content-Type", content_type)),
            None if matches!(request.body, RequestBody::Text { .. }) => {
                arguments.push(format!("--header {}", quote("Content-Type:")));
            }
            None => {}
        }
    }
    let user_headers = request
        .headers
        .iter()
        .filter(|(name, _)| !(is_multipart && name.eq_ignore_ascii_case("content-type")));
    for (name, value) in user_headers {
        if is_credential_header(name) {
            arguments.push(header(name, &format!("<{name}>")));
        } else {
            arguments.push(header(name, value));
        }
    }
    arguments
}

fn header(name: &str, value: &str) -> String {
    let line = if value.is_empty() {
        format!("{name};")
    } else {
        format!("{name}: {value}")
    };
    format!("--header {}", quote(&line))
}

fn body_arguments(body: &RequestBody) -> Vec<String> {
    match body {
        RequestBody::Empty => Vec::new(),
        RequestBody::Text { text, .. } => vec![format!("--data-raw {}", quote(text))],
        RequestBody::Form(fields) => vec![format!("--data-raw {}", quote(&encode_form(fields)))],
        RequestBody::Multipart(parts) => parts.iter().map(part_argument).collect(),
        RequestBody::File { path, .. } => vec![format!("--data-binary {}", quote(&format!("@{}", path.display())))],
    }
}

fn part_argument(part: &Part) -> String {
    match &part.value {
        PartValue::Text(text) => {
            format!("--form-string {}", quote(&format!("{}={text}", part.name)))
        }
        PartValue::File(path) => format!(
            "--form {}",
            quote(&format!("{}=@{}", part.name, quoted_form_path(path)))
        ),
    }
}

fn quoted_form_path(path: &Path) -> String {
    let escaped = path.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(test)]
#[path = "../tests/curl.rs"]
mod tests;
