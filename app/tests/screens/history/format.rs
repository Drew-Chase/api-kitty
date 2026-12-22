use jiff::{Timestamp, tz::TimeZone};

use super::{duration, exact, relative};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn durations_use_the_unit_that_reads_best() {
    assert_eq!(duration(0), "0 ms");
    assert_eq!(duration(999), "999 ms");
    assert_eq!(duration(2_100), "2.1 s");
    assert_eq!(duration(65_000), "1 min 5 s");
}

#[test]
fn times_are_relative_to_now() {
    let now = at("2026-12-22T12:00:00Z");
    let ago = |sent: &str| relative(at(sent), now, &TimeZone::UTC);
    assert_eq!(ago("2026-12-22T11:59:30Z"), "just now");
    assert_eq!(ago("2026-12-22T12:00:30Z"), "just now");
    assert_eq!(ago("2026-12-22T11:42:00Z"), "18 min ago");
    assert_eq!(ago("2026-12-22T09:00:00Z"), "3 h ago");
    assert_eq!(ago("2026-12-21T23:00:00Z"), "yesterday");
    assert_eq!(ago("2026-12-18T12:00:00Z"), "4 days ago");
    assert_eq!(ago("2026-01-02T12:00:00Z"), "2 Jan");
    assert_eq!(ago("2025-12-12T12:00:00Z"), "12 Dec 2025");
}

#[test]
fn the_exact_time_names_the_day() {
    let sent = at("2026-12-02T08:05:09Z");
    assert_eq!(exact(sent, &TimeZone::UTC), "2 Dec 2026, 08:05:09");
}
