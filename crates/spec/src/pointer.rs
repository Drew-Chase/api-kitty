use std::{fmt, str::FromStr};

use serde_json::Value;

use crate::SpecError;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Pointer(Vec<String>);

impl Pointer {
    pub fn root() -> Self {
        Self::default()
    }

    pub fn parse(text: &str) -> Result<Self, SpecError> {
        if text.is_empty() {
            return Ok(Self::root());
        }
        let invalid = || SpecError::InvalidPointer(text.to_owned());
        let segments = text.strip_prefix('/').ok_or_else(invalid)?.split('/');
        segments
            .map(unescape)
            .collect::<Option<_>>()
            .map(Self)
            .ok_or_else(invalid)
    }

    pub fn child(&self, key: impl ToString) -> Self {
        let mut segments = self.0.clone();
        segments.push(key.to_string());
        Self(segments)
    }

    pub fn parent(&self) -> Option<Self> {
        let (_, rest) = self.0.split_last()?;
        Some(Self(rest.to_vec()))
    }

    pub fn segments(&self) -> &[String] {
        &self.0
    }

    pub fn last(&self) -> Option<&str> {
        self.0.last().map(String::as_str)
    }

    pub fn starts_with(&self, ancestor: &Pointer) -> bool {
        self.0.starts_with(&ancestor.0)
    }

    pub(crate) fn from_fragment(reference: &str) -> Option<Self> {
        let decoded = percent_decode(reference.strip_prefix('#')?)?;
        Self::parse(&decoded).ok()
    }

    pub(crate) fn to_fragment(&self) -> String {
        format!("#{}", percent_encode(&self.to_string()))
    }

    pub(crate) fn lookup<'a>(&self, value: &'a Value) -> Option<&'a Value> {
        self.0.iter().try_fold(value, |value, segment| step(value, segment))
    }

    pub(crate) fn lookup_mut<'a>(&self, value: &'a mut Value) -> Option<&'a mut Value> {
        self.0.iter().try_fold(value, |value, segment| match value {
            Value::Object(entries) => entries.get_mut(segment),
            Value::Array(items) => items.get_mut(array_index(segment)?),
            _ => None,
        })
    }
}

impl fmt::Display for Pointer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|segment| write!(formatter, "/{}", segment.replace('~', "~0").replace('/', "~1")))
    }
}

impl FromStr for Pointer {
    type Err = SpecError;

    fn from_str(text: &str) -> Result<Self, SpecError> {
        Self::parse(text)
    }
}

pub(crate) fn step<'a>(value: &'a Value, segment: &str) -> Option<&'a Value> {
    match value {
        Value::Object(entries) => entries.get(segment),
        Value::Array(items) => items.get(array_index(segment)?),
        _ => None,
    }
}

pub(crate) fn array_index(segment: &str) -> Option<usize> {
    let has_leading_zero = segment.len() > 1 && segment.starts_with('0');
    let only_digits = !segment.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit());
    (only_digits && !has_leading_zero)
        .then(|| segment.parse().ok())
        .flatten()
}

fn unescape(segment: &str) -> Option<String> {
    let mut plain = String::with_capacity(segment.len());
    let mut characters = segment.chars();
    while let Some(character) = characters.next() {
        plain.push(match character {
            '~' => match characters.next()? {
                '0' => '~',
                '1' => '/',
                _ => return None,
            },
            other => other,
        });
    }
    Some(plain)
}

fn percent_decode(text: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        rest = tail;
        if first != b'%' {
            bytes.push(first);
            continue;
        }
        let digits = std::str::from_utf8(tail.get(..2)?).ok()?;
        bytes.push(u8::from_str_radix(digits, 16).ok()?);
        rest = &tail[2..];
    }
    String::from_utf8(bytes).ok()
}

fn percent_encode(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            ' ' | '"' | '%' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' | '#' => {
                format!("%{:02X}", character as u32)
            }
            other => other.to_string(),
        })
        .collect()
}

#[cfg(test)]
#[path = "../tests/pointer.rs"]
mod tests;
