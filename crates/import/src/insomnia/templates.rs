use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde_json::Value;

const MOST_LEVELS: usize = 130;

static VARIABLES: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"\{\{([^{}]*)\}\}").ok());
static TAGS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?s)\{%-?\s*(\w*).*?%\}").ok());
static KEYS: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"\[\s*\\?['"]([^'"\\\]]*)\\?['"]\s*\]"#).ok());

pub(crate) fn plain(text: &str) -> String {
    if !text.contains("{{") && !text.contains("{%") {
        return text.to_owned();
    }
    let (Some(variables), Some(tags), Some(keys)) = (&*VARIABLES, &*TAGS, &*KEYS) else {
        return text.to_owned();
    };
    let untagged = tags.replace_all(text, |found: &Captures| {
        let name = Some(&found[1]).filter(|name| !name.is_empty()).unwrap_or("tag");
        format!("{{{{{name} tag}}}}")
    });
    let read = variables.replace_all(&untagged, |found: &Captures| {
        let name = keys.replace_all(found[1].trim(), ".$1");
        let name = name.strip_prefix('_').unwrap_or(&name).trim_start_matches('.');
        format!("{{{{{}}}}}", name.trim())
    });
    read.into_owned()
}

pub(crate) fn plain_values(value: &mut Value) {
    plain_within(value, MOST_LEVELS);
}

fn plain_within(value: &mut Value, levels: usize) {
    if levels == 0 {
        return;
    }
    match value {
        Value::String(text) => *text = plain(text),
        Value::Array(items) => items.iter_mut().for_each(|item| plain_within(item, levels - 1)),
        Value::Object(fields) => fields.values_mut().for_each(|field| plain_within(field, levels - 1)),
        _ => {}
    }
}

#[cfg(test)]
#[path = "../../tests/insomnia/templates.rs"]
mod tests;
