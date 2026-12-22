use std::path::PathBuf;
use std::time::Duration;

use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum HttpError {
    #[error("The URL can't be used: {0}.")]
    InvalidUrl(String),
    #[error("\"{0}\" is not a valid HTTP method. Use a single word such as GET or POST.")]
    InvalidMethod(String),
    #[error("\"{0}\" is not a valid header name. Use letters, digits and hyphens, without spaces or colons.")]
    InvalidHeaderName(String),
    #[error(
        "The value of the \"{0}\" header has characters that can't be sent. Remove line breaks and control characters."
    )]
    InvalidHeaderValue(String),
    #[error("No value for the path parameters: {}. Fill them in and send again.", .0.join(", "))]
    MissingPathValues(Vec<String>),
    #[error("Could not read {}: {problem}. Check that the file exists and can be opened.", .path.display())]
    File { path: PathBuf, problem: String },
    #[error("The request was cancelled.")]
    Cancelled,
    #[error("No complete response within {0:?}. Raise the timeout or check the server.")]
    TimedOut(Duration),
    #[error("{0}")]
    NoConnection(String),
    #[error("{0}")]
    Tls(String),
    #[error("The request failed: {0}.")]
    Other(String),
}

#[cfg(test)]
#[path = "../tests/error.rs"]
mod tests;
