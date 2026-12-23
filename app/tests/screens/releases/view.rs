use jiff::tz::TimeZone;

use super::*;

#[test]
fn dates_are_written_out() {
    let date = "2026-12-02T10:00:00Z".parse().unwrap();
    assert_eq!(day(date, &TimeZone::UTC), "December 2, 2026");
}

#[test]
fn progress_is_a_whole_percentage() {
    assert_eq!(installing(0.427), "Updating 42%");
}
