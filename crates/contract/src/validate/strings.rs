use serde_json::Value;

use super::session::Session;
use crate::format;
use crate::json::shorten;

impl Session<'_> {
    pub(super) fn check_string(&mut self, schema: &Value, text: &str) {
        if !self.spend(text.len() / 64) {
            return;
        }
        self.check_length(schema, text);
        if let Some(source) = schema.get("pattern").and_then(Value::as_str)
            && let Some(regex) = self.pattern(source)
            && !regex.is_match(text)
        {
            self.report(format!("should match the pattern {}", shorten(source)));
        }
        if let Some(name) = schema.get("format").and_then(Value::as_str)
            && !format::text_matches(name, text)
        {
            self.report(format!("should be in {name} format, but is \"{}\"", shorten(text)));
        }
    }

    fn check_length(&mut self, schema: &Value, text: &str) {
        let minimum = schema.get("minLength").and_then(Value::as_u64);
        let maximum = schema.get("maxLength").and_then(Value::as_u64);
        if minimum.is_none() && maximum.is_none() {
            return;
        }
        let length = text.chars().count() as u64;
        if let Some(minimum) = minimum.filter(|minimum| length < *minimum) {
            self.report(format!("should have a length of at least {minimum}, but has {length}"));
        }
        if let Some(maximum) = maximum.filter(|maximum| length > *maximum) {
            self.report(format!("should have a length of at most {maximum}, but has {length}"));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/validate/strings.rs"]
mod tests;
