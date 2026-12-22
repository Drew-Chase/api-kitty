use std::fmt;
use std::path::PathBuf;
use std::time::Duration;

use crate::Secret;
use crate::headers::redacted_headers;

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_MAX_BODY_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub query: Vec<(String, String)>,
    pub headers: Vec<(String, String)>,
    pub body: RequestBody,
    pub auth: Vec<Auth>,
    pub options: RequestOptions,
}

impl HttpRequest {
    pub fn new(method: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            url: url.into(),
            query: Vec::new(),
            headers: Vec::new(),
            body: RequestBody::Empty,
            auth: Vec::new(),
            options: RequestOptions::default(),
        }
    }
}

impl fmt::Debug for HttpRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let query_names: Vec<&str> = self.query.iter().map(|(name, _)| name.as_str()).collect();
        formatter
            .debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("query_names", &query_names)
            .field("headers", &redacted_headers(&self.headers))
            .field("body", &self.body)
            .field("auth", &self.auth)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub enum RequestBody {
    Empty,
    Text { content_type: String, text: String },
    Form(Vec<(String, String)>),
    Multipart(Vec<Part>),
    File { content_type: String, path: PathBuf },
}

impl fmt::Debug for RequestBody {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match self {
            Self::Empty => "Empty",
            Self::Text { .. } => "Text",
            Self::Form(_) => "Form",
            Self::Multipart(_) => "Multipart",
            Self::File { .. } => "File",
        };
        formatter.write_str(kind)
    }
}

#[derive(Clone, Debug)]
pub struct Part {
    pub name: String,
    pub value: PartValue,
}

#[derive(Clone)]
pub enum PartValue {
    Text(String),
    File(PathBuf),
}

impl fmt::Debug for PartValue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(_) => formatter.write_str("Text"),
            Self::File(path) => formatter.debug_tuple("File").field(path).finish(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Auth {
    Basic { username: Secret, password: Secret },
    Bearer(Secret),
    Header { name: String, value: Secret },
    Query { name: String, value: Secret },
    Cookie { name: String, value: Secret },
}

#[derive(Clone, Debug)]
pub struct RequestOptions {
    pub timeout: Duration,
    pub follow_redirects: bool,
    pub verify_tls: bool,
    pub max_body_bytes: u64,
}

impl Default for RequestOptions {
    fn default() -> Self {
        Self {
            timeout: DEFAULT_TIMEOUT,
            follow_redirects: true,
            verify_tls: true,
            max_body_bytes: DEFAULT_MAX_BODY_BYTES,
        }
    }
}
