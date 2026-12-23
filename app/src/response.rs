mod example;
mod pretty;

use std::sync::Arc;

use kitten_contract::{Dialect, ReceivedResponse, ResponseReport, check_response};
use kitten_http::{HttpError, HttpResponse};
use kitten_ui::code_editor::CodeLanguage;
use kitten_ui::text_view::TextDocument;
use serde_json::Value;

use crate::request::Redactor;
use crate::state::{OperationKey, Snapshot};
use pretty::pretty_json;

pub(crate) use example::write_example;
pub use example::{ExampleError, SavedExample};

pub struct Answer {
    pub response: HttpResponse,
    pub body: ResponseBody,
    pub report: Option<ResponseReport>,
    pub(crate) redactor: Redactor,
}

pub enum ResponseBody {
    Empty,
    Text(Arc<TextDocument>),
    Binary,
}

impl ResponseBody {
    fn read(response: &HttpResponse) -> Self {
        if response.body.is_empty() {
            return Self::Empty;
        }
        if let Some(json) = pretty_json(&response.body) {
            return Self::text(json, CodeLanguage::Json);
        }
        match readable_text(response) {
            Some(text) => Self::text(text.to_owned(), CodeLanguage::Plain),
            None => Self::Binary,
        }
    }

    fn text(text: String, language: CodeLanguage) -> Self {
        Self::Text(Arc::new(TextDocument::new(text, language)))
    }
}

fn readable_text(response: &HttpResponse) -> Option<&str> {
    let text = match std::str::from_utf8(&response.body) {
        Ok(text) => text,
        Err(error) if response.truncated && error.error_len().is_none() => {
            std::str::from_utf8(&response.body[..error.valid_up_to()]).ok()?
        }
        Err(_) => return None,
    };
    (!text.contains('\0')).then_some(text)
}

impl Answer {
    pub(crate) fn read(
        snapshot: &Snapshot,
        operation: &OperationKey,
        response: HttpResponse,
        redactor: Redactor,
    ) -> Self {
        Self {
            body: ResponseBody::read(&response),
            report: report(snapshot, operation, &response),
            response,
            redactor,
        }
    }
}

fn report(snapshot: &Snapshot, operation: &OperationKey, response: &HttpResponse) -> Option<ResponseReport> {
    let described = snapshot.outline.operation(operation)?;
    let value: &Value = snapshot.document.get(&described.pointer)?;
    let method = described.method.to_string();
    let received = ReceivedResponse {
        method: &method,
        status: response.status,
        headers: &response.headers,
        body: &response.body,
    };
    let dialect: Dialect = crate::request::dialect(&snapshot.document);
    Some(check_response(snapshot.document.value(), value, &received, dialect))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    NotSent,
    NoConnection,
    TimedOut,
    Tls,
    Cancelled,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendFailure {
    pub kind: FailureKind,
    pub message: String,
}

impl SendFailure {
    pub(crate) fn not_sent(message: impl Into<String>) -> Self {
        Self {
            kind: FailureKind::NotSent,
            message: message.into(),
        }
    }

    pub(crate) fn of(error: &HttpError, redactor: &Redactor) -> Self {
        Self {
            kind: failure_kind(error),
            message: redactor.hide(&error.to_string()),
        }
    }
}

fn failure_kind(error: &HttpError) -> FailureKind {
    match error {
        HttpError::InvalidUrl(_)
        | HttpError::InvalidMethod(_)
        | HttpError::InvalidHeaderName(_)
        | HttpError::InvalidHeaderValue(_)
        | HttpError::MissingPathValues(_)
        | HttpError::File { .. } => FailureKind::NotSent,
        HttpError::Cancelled => FailureKind::Cancelled,
        HttpError::TimedOut(_) => FailureKind::TimedOut,
        HttpError::NoConnection(_) => FailureKind::NoConnection,
        HttpError::Tls(_) => FailureKind::Tls,
        HttpError::Other(_) => FailureKind::Other,
    }
}

#[cfg(test)]
#[path = "../tests/response.rs"]
mod tests;
