use std::cmp::Reverse;

use kitten_spec::{Operation, ParameterLocation};

use super::redact::HIDDEN;

pub(crate) struct SentOperation<'a> {
    pub operation: &'a Operation,
    pub values: Vec<SentValue>,
}

pub(crate) struct SentValue {
    pub location: ParameterLocation,
    pub name: String,
    pub value: String,
}

impl SentValue {
    fn new(location: ParameterLocation, name: String, value: String) -> Self {
        let value = if value == HIDDEN { String::new() } else { value };
        Self { location, name, value }
    }
}

pub(crate) fn find_sent_operation<'a>(
    operations: &'a [Operation],
    method: &str,
    sent: &str,
) -> Option<SentOperation<'a>> {
    let (path, query) = sent.split_once('?').unwrap_or((sent, ""));
    let candidates = operations
        .iter()
        .filter(|operation| operation.method.to_string() == method);
    let matching = candidates.filter_map(|operation| Some((operation, path_values(&operation.path, path)?)));
    let (operation, path_values) =
        matching.min_by_key(|(operation, values)| (values.len(), Reverse(written_length(&operation.path))))?;
    let path_values = path_values
        .into_iter()
        .map(|(name, value)| SentValue::new(ParameterLocation::Path, name, value));
    let query_values = url::form_urlencoded::parse(query.as_bytes())
        .map(|(name, value)| SentValue::new(ParameterLocation::Query, name.into_owned(), value.into_owned()));
    Some(SentOperation {
        operation,
        values: path_values.chain(query_values).collect(),
    })
}

fn path_values(template: &str, path: &str) -> Option<Vec<(String, String)>> {
    let expected: Vec<&str> = template.split('/').collect();
    let actual: Vec<&str> = path.split('/').collect();
    if expected.len() != actual.len() {
        return None;
    }
    let mut values = Vec::new();
    for (expected, actual) in expected.into_iter().zip(actual) {
        values.extend(segment_values(expected, actual)?);
    }
    Some(values)
}

fn segment_values(template: &str, actual: &str) -> Option<Vec<(String, String)>> {
    let (before, placeholders) = split_segment(template);
    let mut rest = actual.strip_prefix(before)?;
    let Some(((last_name, suffix), earlier)) = placeholders.split_last() else {
        return rest.is_empty().then(Vec::new);
    };
    rest = rest.strip_suffix(suffix)?;
    let mut values = Vec::new();
    for (name, after) in earlier {
        let first = rest.chars().next()?.len_utf8();
        let end = first + rest[first..].find(after)?;
        values.push(((*name).to_owned(), decoded(&rest[..end])));
        rest = &rest[end + after.len()..];
    }
    if rest.is_empty() {
        return None;
    }
    values.push(((*last_name).to_owned(), decoded(rest)));
    Some(values)
}

fn split_segment(template: &str) -> (&str, Vec<(&str, &str)>) {
    let mut pieces = template.split('{');
    let before = pieces.next().unwrap_or_default();
    let placeholders = pieces.map(|piece| piece.split_once('}').unwrap_or((piece, "")));
    (before, placeholders.collect())
}

fn written_length(template: &str) -> usize {
    let written = template.split('/').map(|segment| {
        let (before, placeholders) = split_segment(segment);
        before.len() + placeholders.iter().map(|(_, after)| after.len()).sum::<usize>()
    });
    written.sum()
}

fn decoded(segment: &str) -> String {
    let escaped = segment.replace('+', "%2B").replace('&', "%26").replace('=', "%3D");
    let mut pairs = url::form_urlencoded::parse(escaped.as_bytes());
    pairs.next().map(|(name, _)| name.into_owned()).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/request/sent_path.rs"]
mod tests;
