use kitten_spec::Severity;
use kitten_ui::prelude::*;

use crate::response::FailureKind;
use crate::state::{Exchange, OpenDocument, View};

pub struct Message {
    pub mascot: Mascot,
    pub text: String,
}

impl Message {
    pub fn new(mascot: Mascot, text: impl Into<String>) -> Self {
        Self {
            mascot,
            text: text.into(),
        }
    }
}

pub fn counted(count: usize, thing: &str) -> String {
    let ending = if count == 1 { "" } else { "s" };
    format!("{count} {thing}{ending}")
}

pub fn message(
    document: &OpenDocument,
    exchange: Option<&Exchange>,
    view: View,
    changed_endpoints: Option<usize>,
    schema_uses: Option<usize>,
) -> Message {
    let about_view = match view {
        View::Send => exchange.and_then(|exchange| about_exchange(exchange, document)),
        View::Schemas => about_schema(document, schema_uses),
        View::Source => about_problems(document),
        View::Servers => Some(Message::new(Mascot::Idle, sending_to(document))),
        View::Endpoints => None,
    };
    about_view.unwrap_or_else(|| about_changes(document, changed_endpoints))
}

fn about_exchange(exchange: &Exchange, document: &OpenDocument) -> Option<Message> {
    match exchange {
        Exchange::Idle => None,
        Exchange::Sending { .. } => Some(Message::new(Mascot::Sending, sending_to(document))),
        Exchange::Answered(answer) => {
            let response = &answer.response;
            let status = format!("{} {}", response.status, response.reason);
            let text = format!("{} in {} ms", status.trim_end(), response.elapsed.as_millis());
            Some(Message::new(Mascot::for_status(response.status), text))
        }
        Exchange::Failed(failure) => Some(about_failure(failure.kind)),
    }
}

fn sending_to(document: &OpenDocument) -> String {
    match document.active_server() {
        Some(server) => format!("Sending to {}", server.label),
        None => "No server chosen".to_owned(),
    }
}

fn about_failure(kind: FailureKind) -> Message {
    match kind {
        FailureKind::NotSent => Message::new(Mascot::Client, "The request was not sent"),
        FailureKind::NoConnection => Message::new(Mascot::Offline, "The server could not be reached"),
        FailureKind::TimedOut => Message::new(Mascot::Offline, "The server took too long to answer"),
        FailureKind::Tls => Message::new(Mascot::Offline, "A secure connection could not be made"),
        FailureKind::Cancelled => Message::new(Mascot::Idle, "Request cancelled"),
        FailureKind::Other => Message::new(Mascot::Server, "The request failed"),
    }
}

fn about_schema(document: &OpenDocument, uses: Option<usize>) -> Option<Message> {
    let name = document.selected_schema()?;
    let text = match uses? {
        0 => format!("{name} is not used yet"),
        uses => format!("{name} is used in {}", counted(uses, "place")),
    };
    Some(Message::new(Mascot::Idle, text))
}

fn about_problems(document: &OpenDocument) -> Option<Message> {
    let text = match document.problem_count(Severity::Error) {
        0 => return None,
        1 => "1 problem stops this spec from validating".to_owned(),
        count => format!("{count} problems stop this spec from validating"),
    };
    Some(Message::new(Mascot::Client, text))
}

fn about_changes(document: &OpenDocument, changed_endpoints: Option<usize>) -> Message {
    if !document.is_dirty() {
        return Message::new(Mascot::Idle, "All changes saved");
    }
    let text = match changed_endpoints {
        None | Some(0) => "Unsaved changes".to_owned(),
        Some(count) => format!("Unsaved changes in {}", counted(count, "endpoint")),
    };
    Message::new(Mascot::Idle, text)
}
