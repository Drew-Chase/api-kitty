mod auth;
mod classify;
mod client;
mod credential_name;
mod curl;
mod download;
mod error;
mod exchange;
mod headers;
mod path_template;
mod payload;
mod pending;
mod redirect;
mod request;
mod response;
mod secret;
mod target;

pub use bytes::Bytes;
pub use client::HttpClient;
pub use credential_name::is_credential_name;
pub use curl::to_curl;
pub use error::HttpError;
pub use path_template::fill_path;
pub use pending::{CancelHandle, PendingRequest};
pub use request::{Auth, HttpRequest, Part, PartValue, RequestBody, RequestOptions};
pub use response::HttpResponse;
pub use secret::Secret;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;
