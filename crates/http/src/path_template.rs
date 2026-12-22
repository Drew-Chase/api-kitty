use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::HttpError;

const PATH_VALUE: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

pub fn fill_path(template: &str, values: &[(String, String)]) -> Result<String, HttpError> {
    let mut filled = String::with_capacity(template.len());
    let mut missing: Vec<String> = Vec::new();
    let mut rest = template;
    while let Some((before, name, after)) = next_placeholder(rest) {
        filled.push_str(before);
        match value_of(values, name) {
            Some(value) => filled.push_str(&encode_value(name, value)?),
            None if missing.iter().any(|known| known == name) => {}
            None => missing.push(name.to_owned()),
        }
        rest = after;
    }
    filled.push_str(rest);
    if missing.is_empty() {
        Ok(filled)
    } else {
        Err(HttpError::MissingPathValues(missing))
    }
}

fn next_placeholder(text: &str) -> Option<(&str, &str, &str)> {
    let close = text.find('}')?;
    match text[..close].rfind('{') {
        Some(open) => Some((&text[..open], &text[open + 1..close], &text[close + 1..])),
        None => {
            let (skipped, remaining) = text.split_at(close + 1);
            next_placeholder(remaining).map(|(before, name, after)| {
                let start = skipped.len() + before.len();
                (&text[..start], name, after)
            })
        }
    }
}

fn value_of<'a>(values: &'a [(String, String)], name: &str) -> Option<&'a str> {
    values
        .iter()
        .find(|(candidate, value)| candidate == name && !value.is_empty())
        .map(|(_, value)| value.as_str())
}

fn encode_value(name: &str, value: &str) -> Result<String, HttpError> {
    if value == "." || value == ".." {
        return Err(HttpError::InvalidUrl(format!(
            "the path parameter {name} can't be \".\" or \"..\""
        )));
    }
    Ok(utf8_percent_encode(value, PATH_VALUE).to_string())
}

#[cfg(test)]
#[path = "../tests/path_template.rs"]
mod tests;
