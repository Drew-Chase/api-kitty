use kitten_storage::Timestamp;

const SECONDS_PER_DAY: i64 = 86_400;
const DAYS_PER_WEEK: i64 = 7;

pub fn describe_age(opened_at: Timestamp, now: Timestamp) -> String {
    let days = (now.as_second() - opened_at.as_second()).max(0) / SECONDS_PER_DAY;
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
