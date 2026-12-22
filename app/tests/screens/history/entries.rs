use jiff::Timestamp;
use kitten_storage::{HistoryEntry, Uuid};

use super::{Outcome, matching, server_name};
use crate::request::ActiveServer;

fn entry(method: &str, path: &str, status: Option<u16>, error: Option<&str>) -> HistoryEntry {
    HistoryEntry {
        id: Uuid::nil(),
        sent_at: Timestamp::UNIX_EPOCH,
        method: method.to_owned(),
        path: path.to_owned(),
        server: "http://localhost:1".to_owned(),
        status,
        error: error.map(str::to_owned),
        elapsed_ms: 1,
    }
}

fn servers() -> Vec<ActiveServer> {
    vec![ActiveServer {
        template: "http://localhost:1".to_owned(),
        address: "http://localhost:1/".to_owned(),
        label: "Local".to_owned(),
        is_custom: false,
    }]
}

#[test]
fn a_request_without_a_status_failed_or_was_cancelled() {
    let cancelled = entry("GET", "/a", None, Some("The request was cancelled."));
    let refused = entry("GET", "/a", None, Some("Could not connect."));
    assert_eq!(Outcome::of(&cancelled), Outcome::Cancelled);
    assert_eq!(Outcome::of(&refused), Outcome::Failed);
    assert_eq!(Outcome::of(&entry("GET", "/a", Some(201), None)).text(), "201");
}

#[test]
fn servers_are_named_when_known() {
    assert_eq!(server_name("http://localhost:1", &servers()), "Local");
    assert_eq!(server_name("http://elsewhere", &servers()), "http://elsewhere");
}

#[test]
fn the_filter_matches_every_word_against_what_a_row_shows() {
    let history = [
        entry("GET", "/cats", Some(200), None),
        entry("POST", "/visits", None, Some("Could not connect.")),
    ];
    let found = |filter: &str| matching(&history, &servers(), filter);
    assert_eq!(found(""), [0, 1]);
    assert_eq!(found("local"), [0, 1]);
    assert_eq!(found("200 cats"), [0]);
    assert_eq!(found("post failed"), [1]);
    assert_eq!(found("connect"), [1]);
    assert!(found("patch").is_empty());
}
