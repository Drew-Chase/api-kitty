use std::collections::HashSet;

use serde_json::Value;

use super::session::Session;
use crate::json::fingerprint;

impl<'a> Session<'a> {
    pub(super) fn check_array(&mut self, schema: &'a Value, items: &'a [Value]) {
        self.check_item_count(schema, items.len() as u64);
        self.check_items(schema, items);
        self.check_contains(schema, items);
        if schema.get("uniqueItems") == Some(&Value::Bool(true)) {
            self.check_unique(items);
        }
    }

    fn check_item_count(&mut self, schema: &Value, count: u64) {
        let minimum = schema.get("minItems").and_then(Value::as_u64);
        let maximum = schema.get("maxItems").and_then(Value::as_u64);
        if let Some(minimum) = minimum.filter(|minimum| count < *minimum) {
            self.report(format!("should have at least {minimum} items, but has {count}"));
        }
        if let Some(maximum) = maximum.filter(|maximum| count > *maximum) {
            self.report(format!("should have at most {maximum} items, but has {count}"));
        }
    }

    fn check_items(&mut self, schema: &'a Value, items: &'a [Value]) {
        let (prefix, rest) = match (schema.get("prefixItems"), schema.get("items")) {
            (Some(Value::Array(prefix)), rest) => (prefix.as_slice(), rest),
            (_, Some(Value::Array(prefix))) => (prefix.as_slice(), None),
            (_, rest) => (&[][..], rest),
        };
        for (index, item) in items.iter().enumerate() {
            if self.is_full() || !self.spend(1) {
                return;
            }
            if let Some(expected) = prefix.get(index).or(rest) {
                self.evaluate_item(index, expected, item);
            }
        }
    }

    fn check_contains(&mut self, schema: &'a Value, items: &'a [Value]) {
        let Some(wanted) = schema.get("contains") else {
            return;
        };
        let minimum = schema.get("minContains").and_then(Value::as_u64).unwrap_or(1);
        let maximum = schema.get("maxContains").and_then(Value::as_u64);
        let mut matching = 0_u64;
        for item in items {
            if !self.spend(1) {
                return;
            }
            matching += u64::from(self.matches(wanted, item));
        }
        if matching < minimum {
            self.report(format!(
                "should contain at least {minimum} matching items, but has {matching}"
            ));
        }
        if let Some(maximum) = maximum.filter(|maximum| matching > *maximum) {
            self.report(format!(
                "should contain at most {maximum} matching items, but has {matching}"
            ));
        }
    }

    fn check_unique(&mut self, items: &[Value]) {
        let mut seen = HashSet::new();
        for (index, item) in items.iter().enumerate() {
            if !self.spend(1) {
                return;
            }
            if !seen.insert(fingerprint(item)) {
                self.report(format!("should not repeat items, but item {index} is a duplicate"));
                return;
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/validate/arrays.rs"]
mod tests;
