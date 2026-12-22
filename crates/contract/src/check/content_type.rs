use serde_json::{Map, Value};

use super::{Check, CheckOutcome};
use crate::json::shorten;

const MAX_LISTED_TYPES: usize = 5;

struct MediaRange {
    main: String,
    sub: String,
    parameters: Vec<(String, String)>,
}

pub(super) fn is_json(content_type: &str) -> bool {
    parse(content_type).is_some_and(|media| media.sub == "json" || media.sub.ends_with("+json"))
}

pub(super) fn find<'a>(content: &'a Map<String, Value>, content_type: Option<&str>) -> Option<&'a Value> {
    let received = content_type.and_then(parse);
    content
        .iter()
        .filter_map(|(declared, media)| {
            let declared = parse(declared)?;
            let precision = precision(&declared, received.as_ref())?;
            Some((precision, media))
        })
        .reduce(|best, next| if next.0 > best.0 { next } else { best })
        .map(|(_, media)| media)
}

pub(super) fn check(content: &Map<String, Value>, matched: bool, content_type: Option<&str>) -> Check {
    if matched {
        return Check::new("Content type matches", CheckOutcome::Passed);
    }
    let mut expected: Vec<String> = content.keys().take(MAX_LISTED_TYPES).map(|key| shorten(key)).collect();
    if content.len() > MAX_LISTED_TYPES {
        expected.push("...".to_owned());
    }
    let expected = expected.join(" or ");
    let detail = match content_type {
        Some(actual) => format!("Expected {expected}, but got {}", shorten(actual)),
        None => format!("Expected {expected}, but there is no Content-Type header"),
    };
    Check::new("Content type doesn't match", CheckOutcome::Failed).with_detail(detail)
}

fn parse(text: &str) -> Option<MediaRange> {
    let mut parts = text.split(';');
    let (main, sub) = parts.next()?.trim().split_once('/')?;
    let parameters = parts
        .filter_map(|parameter| parameter.split_once('='))
        .map(|(name, value)| {
            (
                name.trim().to_ascii_lowercase(),
                value.trim().trim_matches('"').to_ascii_lowercase(),
            )
        })
        .collect();
    Some(MediaRange {
        main: main.to_ascii_lowercase(),
        sub: sub.to_ascii_lowercase(),
        parameters,
    })
}

fn precision(declared: &MediaRange, received: Option<&MediaRange>) -> Option<(u8, usize)> {
    if declared.main == "*" && declared.sub == "*" {
        return Some((0, 0));
    }
    let received = received?;
    let parameters_match = declared
        .parameters
        .iter()
        .all(|parameter| received.parameters.contains(parameter));
    if declared.main != received.main || !parameters_match {
        return None;
    }
    let level = if declared.sub == received.sub { 2 } else { 1 };
    (declared.sub == received.sub || declared.sub == "*").then_some((level, declared.parameters.len()))
}

#[cfg(test)]
#[path = "../../tests/check/content_type.rs"]
mod tests;
