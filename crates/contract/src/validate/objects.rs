use serde_json::{Map, Value};

use super::session::Session;
use crate::json::shorten;
use crate::refs;

const MAX_MARKER_SCHEMAS: usize = 64;

impl<'a> Session<'a> {
    pub(super) fn check_object(&mut self, schema: &'a Value, map: &'a Map<String, Value>, instance: &'a Value) {
        self.check_property_count(schema, map.len() as u64);
        self.check_required(schema, map);
        self.check_dependencies(schema, map, instance);
        self.check_property_names(schema, map);
        self.check_properties(schema, map);
    }

    fn check_property_count(&mut self, schema: &Value, count: u64) {
        let minimum = schema.get("minProperties").and_then(Value::as_u64);
        let maximum = schema.get("maxProperties").and_then(Value::as_u64);
        if let Some(minimum) = minimum.filter(|minimum| count < *minimum) {
            self.report(format!("should have at least {minimum} properties, but has {count}"));
        }
        if let Some(maximum) = maximum.filter(|maximum| count > *maximum) {
            self.report(format!("should have at most {maximum} properties, but has {count}"));
        }
    }

    fn check_required(&mut self, schema: &Value, map: &Map<String, Value>) {
        let Some(Value::Array(required)) = schema.get("required") else {
            return;
        };
        if !self.spend(required.len()) {
            return;
        }
        for name in required.iter().filter_map(Value::as_str) {
            if self.is_full() {
                return;
            }
            if !map.contains_key(name) && !self.may_be_absent(name) {
                self.report_at(name, "is missing, but the spec requires it");
            }
        }
    }

    fn may_be_absent(&mut self, name: &str) -> bool {
        if !self.spend(self.schemas_for_current_instance().count()) {
            return true;
        }
        let keywords = self.direction.exempting_keywords();
        self.schemas_for_current_instance()
            .any(|schema| marks_property(self.root, schema, name, keywords))
    }

    fn check_dependencies(&mut self, schema: &'a Value, map: &'a Map<String, Value>, instance: &'a Value) {
        if let Some(Value::Object(dependencies)) = schema.get("dependentRequired") {
            for (trigger, needed) in dependencies {
                let Some(needed) = needed.as_array().filter(|_| map.contains_key(trigger)) else {
                    continue;
                };
                if !self.spend(needed.len()) {
                    return;
                }
                for name in needed.iter().filter_map(Value::as_str) {
                    if !map.contains_key(name) {
                        let trigger = shorten(trigger);
                        self.report_at(name, format!("is missing, but is required when {trigger} is present"));
                    }
                }
            }
        }
        if let Some(Value::Object(dependencies)) = schema.get("dependentSchemas") {
            for (trigger, dependent) in dependencies {
                if map.contains_key(trigger) {
                    self.evaluate(dependent, instance);
                }
            }
        }
    }

    fn check_property_names(&mut self, schema: &'a Value, map: &Map<String, Value>) {
        let Some(names) = schema.get("propertyNames") else {
            return;
        };
        for key in map.keys() {
            if self.is_full() || !self.spend(1) {
                return;
            }
            if !self.matches_name(names, key) {
                self.report_at(key, "has a name the schema does not allow");
            }
        }
    }

    fn check_properties(&mut self, schema: &'a Value, map: &'a Map<String, Value>) {
        let properties = schema.get("properties").and_then(Value::as_object);
        let patterns = schema.get("patternProperties").and_then(Value::as_object);
        let additional = schema.get("additionalProperties");
        if properties.is_none() && patterns.is_none() && additional.is_none() {
            return;
        }
        for (key, value) in map {
            if self.is_full() || !self.spend(1) {
                return;
            }
            let declared = properties.and_then(|properties| properties.get(key));
            if let Some(expected) = declared {
                self.evaluate_property(key, expected, value);
            }
            let matched = patterns.is_some_and(|patterns| self.check_patterns(patterns, key, value));
            if declared.is_none() && !matched {
                self.check_additional(additional, key, value);
            }
        }
    }

    fn check_patterns(&mut self, patterns: &'a Map<String, Value>, key: &str, value: &'a Value) -> bool {
        let mut matched = false;
        for (source, expected) in patterns {
            if !self.spend(1) {
                return true;
            }
            match self.pattern(source) {
                Some(regex) if regex.is_match(key) => {
                    matched = true;
                    self.evaluate_property(key, expected, value);
                }
                Some(_) => {}
                None => matched = true,
            }
        }
        matched
    }

    fn check_additional(&mut self, additional: Option<&'a Value>, key: &str, value: &'a Value) {
        match additional {
            Some(Value::Bool(false)) => {
                self.report_at(key, "is not a property the schema allows");
            }
            Some(expected) => self.evaluate_property(key, expected, value),
            None => {}
        }
    }
}

fn marks_property(root: &Value, schema: &Value, name: &str, keywords: &[&str]) -> bool {
    let mut pending = vec![schema];
    let mut visited = 0;
    while let Some(next) = pending.pop() {
        visited += 1;
        if visited > MAX_MARKER_SCHEMAS {
            return false;
        }
        let Some(schema) = refs::follow(root, next) else {
            continue;
        };
        let marked = schema
            .get("properties")
            .and_then(|properties| properties.get(name))
            .and_then(|property| refs::follow(root, property))
            .is_some_and(|property| {
                keywords
                    .iter()
                    .any(|keyword| property.get(keyword) == Some(&Value::Bool(true)))
            });
        if marked {
            return true;
        }
        if let Some(Value::Array(members)) = schema.get("allOf") {
            pending.extend(members.iter().take(MAX_MARKER_SCHEMAS));
        }
    }
    false
}

#[cfg(test)]
#[path = "../../tests/validate/objects.rs"]
mod tests;
