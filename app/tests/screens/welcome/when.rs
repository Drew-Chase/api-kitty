use super::*;
use jiff::tz::offset;

fn at(text: &str) -> Timestamp {
    text.parse().expect("a valid timestamp")
}

fn utc() -> TimeZone {
    TimeZone::UTC
}

#[test]
fn ages_read_as_plain_words() {
    let now = at("2026-12-22T12:00:00Z");
    assert_eq!(describe_age(at("2026-12-22T11:00:00Z"), now, &utc()), "today");
    assert_eq!(describe_age(at("2026-12-18T12:00:00Z"), now, &utc()), "4 days ago");
    assert_eq!(describe_age(at("2026-12-12T12:00:00Z"), now, &utc()), "last week");
    assert_eq!(describe_age(at("2026-11-10T12:00:00Z"), now, &utc()), "6 weeks ago");
}

#[test]
fn an_evening_yesterday_is_yesterday_the_next_morning() {
    let opened = at("2026-12-21T22:00:00Z");
    let morning = at("2026-12-22T08:00:00Z");
    assert_eq!(describe_age(opened, morning, &utc()), "yesterday");
}

#[test]
fn days_are_counted_in_the_local_zone() {
    let zone = TimeZone::fixed(offset(10));
    let opened = at("2026-12-21T22:00:00Z");
    let evening = at("2026-12-22T10:00:00Z");
    assert_eq!(describe_age(opened, evening, &zone), "today");
    assert_eq!(describe_age(opened, evening, &utc()), "yesterday");
}

#[test]
fn a_time_in_the_future_reads_as_today() {
    assert_eq!(
        describe_age(at("2026-12-23T10:00:00Z"), at("2026-12-22T10:00:00Z"), &utc()),
        "today"
    );
}

#[test]
fn endpoint_counts_agree_with_the_number() {
    assert_eq!(describe_endpoints(None), None);
    assert_eq!(describe_endpoints(Some(1)).as_deref(), Some("1 endpoint"));
    assert_eq!(describe_endpoints(Some(11)).as_deref(), Some("11 endpoints"));
}
