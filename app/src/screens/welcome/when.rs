use jiff::{Timestamp, tz::TimeZone};

const DAYS_PER_WEEK: i32 = 7;

pub fn describe_age(opened_at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let opened = opened_at.to_zoned_datetime(zone.clone()).date();
    let today = now.to_zoned_datetime(zone.clone()).date();
    let days = opened.until(today).map_or(0, |span| span.get_days()).max(0);
    match days {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        2..=6 => format!("{days} days ago"),
        7..=13 => "last week".to_owned(),
        _ => format!("{} weeks ago", days / DAYS_PER_WEEK),
    }
}

pub fn describe_endpoints(count: Option<u32>) -> Option<String> {
    match count? {
        1 => Some("1 endpoint".to_owned()),
        count => Some(format!("{count} endpoints")),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/welcome/when.rs"]
mod tests;
