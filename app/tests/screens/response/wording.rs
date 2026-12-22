use std::time::Duration;

use super::*;
use crate::response::{FailureKind, SendFailure};

fn failure(kind: FailureKind, message: &str) -> FailureText {
    failure_text(&SendFailure {
        kind,
        message: message.to_owned(),
    })
}

#[test]
fn formats_times_and_sizes() {
    assert_eq!(duration(Duration::from_millis(148)), "148 ms");
    assert_eq!(duration(Duration::from_millis(2100)), "2.1 s");
    assert_eq!(waited(Duration::from_millis(400)), "0.4 s");
    assert_eq!(size(312), "312 B");
    assert_eq!(size(2048), "2.0 KB");
    assert_eq!(size(5 * 1024 * 1024), "5.0 MB");
}

#[test]
fn clips_on_character_boundaries() {
    assert_eq!(clip("cafe", 10), "cafe");
    assert_eq!(clip("\u{e9}\u{e9}\u{e9}", 2), "\u{e9}\u{e9}...");
}

#[test]
fn every_kind_of_failure_offers_to_try_again() {
    let kinds = [
        FailureKind::NotSent,
        FailureKind::NoConnection,
        FailureKind::TimedOut,
        FailureKind::Tls,
        FailureKind::Cancelled,
        FailureKind::Other,
    ];
    for kind in kinds {
        assert!(failure(kind, "Reason.").remedies.contains(&Remedy::TryAgain));
    }
}

#[test]
fn a_certificate_problem_keeps_its_explanation() {
    let text = failure(FailureKind::Tls, "A secure connection could not be set up.");
    assert_eq!(text.title, "Secure connection failed");
    assert_eq!(text.message, "A secure connection could not be set up.");
    assert!(text.remedies.contains(&Remedy::OpenSettings));
}

#[test]
fn an_unexpected_connection_message_is_shown_as_it_is() {
    assert_eq!(failure(FailureKind::NoConnection, "No route.").message, "No route.");
}
