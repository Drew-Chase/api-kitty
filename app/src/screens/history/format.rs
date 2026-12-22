use jiff::{Timestamp, ZonedDateTime, tz::TimeZone};

const MINUTE: i64 = 60;
const HOUR: i64 = 60 * MINUTE;
const DAYS_IN_A_WEEK: i32 = 7;

pub fn duration(milliseconds: u64) -> String {
    match milliseconds {
        0..1000 => format!("{milliseconds} ms"),
        1000..60_000 => format!("{}.{} s", milliseconds / 1000, milliseconds % 1000 / 100),
        _ => format!("{} min {} s", milliseconds / 60_000, milliseconds % 60_000 / 1000),
    }
}

pub fn exact(sent: Timestamp, zone: &TimeZone) -> String {
    sent.to_zoned_datetime(zone.clone())
        .strftime("%-d %b %Y, %H:%M:%S")
        .to_string()
}

pub fn relative(sent: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let seconds = now.as_second().saturating_sub(sent.as_second());
    let sent = sent.to_zoned_datetime(zone.clone());
    let now = now.to_zoned_datetime(zone.clone());
    let days = days_between(&sent, &now);
    match (seconds, days) {
        (..MINUTE, _) => "just now".to_owned(),
        (MINUTE..HOUR, _) => format!("{} min ago", seconds / MINUTE),
        (_, 0) => format!("{} h ago", seconds / HOUR),
        (_, 1) => "yesterday".to_owned(),
        (_, ..DAYS_IN_A_WEEK) => format!("{days} days ago"),
        _ if sent.year() == now.year() => sent.strftime("%-d %b").to_string(),
        _ => sent.strftime("%-d %b %Y").to_string(),
    }
}

fn days_between(earlier: &ZonedDateTime, later: &ZonedDateTime) -> i32 {
    let span = earlier.date().until(later.date());
    span.map_or(0, |span| span.get_days())
}

#[cfg(test)]
#[path = "../../../tests/screens/history/format.rs"]
mod tests;
