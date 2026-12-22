use std::collections::HashMap;

use serde_json::Value;

const SCHEMA_PREFIX: &str = "#/components/schemas/";

pub fn count_uses(document: &Value) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    let mut pending = vec![document];
    while let Some(value) = pending.pop() {
        match value {
            Value::Object(map) => {
                if let Some(name) = map
                    .get("$ref")
                    .and_then(Value::as_str)
                    .and_then(|target| target.strip_prefix(SCHEMA_PREFIX))
                {
                    *counts.entry(name.to_owned()).or_insert(0) += 1;
                }
                pending.extend(map.values());
            }
            Value::Array(items) => pending.extend(items),
            _ => {}
        }
    }
    counts
}

#[cfg(test)]
#[path = "../../../tests/screens/palette/uses.rs"]
mod tests;
