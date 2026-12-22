use serde_json::Value;

use super::session::Session;
use crate::json::{self, Kind, declared_types, describe_type, show};

const MAX_LISTED_VALUES: usize = 8;

impl<'a> Session<'a> {
    pub(super) fn check_type(&mut self, schema: &Value, instance: &Value) -> bool {
        let types = declared_types(schema);
        let kind = Kind::of(instance);
        if types.is_empty() || types.iter().any(|name| kind.satisfies(name)) {
            return true;
        }
        let expected: Vec<&str> = types.iter().take(MAX_LISTED_VALUES).copied().collect();
        let expected: Vec<&str> = expected.into_iter().map(describe_type).collect();
        let actual = match (kind, types.contains(&"integer")) {
            (Kind::Number, true) => "has a fraction",
            _ => return self.report_wrong_type(&expected, kind),
        };
        self.report(format!("should be {}, but {actual}", expected.join(" or ")));
        false
    }

    fn report_wrong_type(&mut self, expected: &[&str], kind: Kind) -> bool {
        self.report(format!(
            "should be {}, but is {}",
            expected.join(" or "),
            kind.description()
        ));
        false
    }

    pub(super) fn check_fixed_values(&mut self, schema: &Value, instance: &Value) {
        if let Some(expected) = schema.get("const")
            && !json::equal(expected, instance)
        {
            self.report(format!("should be {}, but is {}", show(expected), show(instance)));
        }
        let Some(Value::Array(allowed)) = schema.get("enum") else {
            return;
        };
        if self.spend(allowed.len()) && !allowed.iter().any(|value| json::equal(value, instance)) {
            self.report(format!("should be one of {}, but is {}", list(allowed), show(instance)));
        }
    }
}

fn list(values: &[Value]) -> String {
    let mut shown: Vec<String> = values.iter().take(MAX_LISTED_VALUES).map(show).collect();
    if values.len() > MAX_LISTED_VALUES {
        shown.push("...".to_owned());
    }
    shown.join(", ")
}

#[cfg(test)]
#[path = "../../tests/validate/values.rs"]
mod tests;
