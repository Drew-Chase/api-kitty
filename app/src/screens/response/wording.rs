use std::time::Duration;

use kitten_ui::mascot::Mascot;

use crate::response::{FailureKind, SendFailure};

const UNITS: [&str; 3] = ["KB", "MB", "GB"];
const LONGEST_MESSAGE: usize = 600;
const NO_CONNECTION_PREFIX: &str = "Could not connect to ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Remedy {
    TryAgain,
    ChangeServer,
    OpenSettings,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct FailureText {
    pub title: &'static str,
    pub message: String,
    pub mascot: Mascot,
    pub remedies: &'static [Remedy],
}

pub(super) fn failure_text(failure: &SendFailure) -> FailureText {
    use Remedy::{ChangeServer, OpenSettings, TryAgain};
    let detail = || clip(&failure.message, LONGEST_MESSAGE);
    let (title, message, mascot, remedies): (_, _, _, &'static [Remedy]) = match failure.kind {
        FailureKind::NoConnection => (
            "Couldn't connect",
            no_connection(&failure.message),
            Mascot::Offline,
            &[TryAgain, ChangeServer],
        ),
        FailureKind::TimedOut => (
            "That took too long",
            detail(),
            Mascot::Offline,
            &[TryAgain, OpenSettings],
        ),
        FailureKind::Tls => (
            "Secure connection failed",
            detail(),
            Mascot::Server,
            &[TryAgain, ChangeServer, OpenSettings],
        ),
        FailureKind::Cancelled => (
            "Request cancelled",
            "You stopped it before a response came back.".to_owned(),
            Mascot::Idle,
            &[TryAgain],
        ),
        FailureKind::NotSent => ("The request wasn't sent", detail(), Mascot::Client, &[TryAgain]),
        FailureKind::Other => ("The request failed", detail(), Mascot::Client, &[TryAgain]),
    };
    FailureText {
        title,
        message,
        mascot,
        remedies,
    }
}

fn no_connection(message: &str) -> String {
    let host = message
        .strip_prefix(NO_CONNECTION_PREFIX)
        .and_then(|rest| rest.split_once(" (").map(|(host, _)| host));
    match host {
        Some(host) => format!(
            "Nothing answered at {}. Check that the server is running, or choose another server.",
            clip(host, LONGEST_MESSAGE)
        ),
        None => clip(message, LONGEST_MESSAGE),
    }
}

pub(super) fn duration(elapsed: Duration) -> String {
    if elapsed < Duration::from_secs(1) {
        format!("{} ms", elapsed.as_millis())
    } else {
        format!("{:.1} s", elapsed.as_secs_f64())
    }
}

pub(super) fn waited(elapsed: Duration) -> String {
    format!("{:.1} s", elapsed.as_secs_f64())
}

pub(super) fn size(bytes: usize) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut amount = bytes as f64;
    let mut unit = "";
    for next in UNITS {
        if amount < 1024. {
            break;
        }
        amount /= 1024.;
        unit = next;
    }
    format!("{amount:.1} {unit}")
}

pub(super) fn clip(text: &str, longest: usize) -> String {
    match text.char_indices().nth(longest) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/response/wording.rs"]
mod tests;
