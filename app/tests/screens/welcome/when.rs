use super::*;

fn at(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).expect("a valid timestamp")
}

const DAY: i64 = 86_400;

#[test]
fn ages_read_as_plain_words() {
    let now = at(100 * DAY);
    assert_eq!(describe_age(at(100 * DAY - 60), now), "today");
    assert_eq!(describe_age(at(99 * DAY - 5), now), "yesterday");
    assert_eq!(describe_age(at(96 * DAY), now), "4 days ago");
    assert_eq!(describe_age(at(90 * DAY), now), "last week");
    assert_eq!(describe_age(at(60 * DAY), now), "5 weeks ago");
}

#[test]
fn a_time_in_the_future_reads_as_today() {
    assert_eq!(describe_age(at(10 * DAY), at(DAY)), "today");
}

#[test]
fn endpoint_counts_agree_with_the_number() {
    assert_eq!(describe_endpoints(None), None);
    assert_eq!(describe_endpoints(Some(1)).as_deref(), Some("1 endpoint"));
    assert_eq!(describe_endpoints(Some(11)).as_deref(), Some("11 endpoints"));
}
