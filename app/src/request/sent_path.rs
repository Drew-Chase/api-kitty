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
    let (operation, path_values) = matching.min_by_key(|(_, values)| values.len())?;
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
        match placeholder(expected) {
            Some(name) if !actual.is_empty() => values.push((name.to_owned(), decoded(actual))),
            _ if expected == actual => {}
            _ => return None,
        }
    }
    Some(values)
}

fn placeholder(segment: &str) -> Option<&str> {
    segment.strip_prefix('{')?.strip_suffix('}')
}

fn decoded(segment: &str) -> String {
    let escaped = segment.replace('+', "%2B").replace('&', "%26").replace('=', "%3D");
    let mut pairs = url::form_urlencoded::parse(escaped.as_bytes());
    pairs.next().map(|(name, _)| name.into_owned()).unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/request/sent_path.rs"]
mod tests;
