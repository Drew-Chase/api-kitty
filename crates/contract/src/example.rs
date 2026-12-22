mod flatten;
mod scalars;

use serde_json::{Map, Value};

use crate::dialect::Dialect;
use crate::json::{count_nodes, declared_types};
use flatten::Flattened;

const MAX_DEPTH: usize = 8;
const MAX_NODES: usize = 2_000;
const MAX_ITEMS: u64 = 5;
const MAX_PROPERTIES: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Any,
    Request,
}

struct Generator<'a> {
    root: &'a Value,
    dialect: Dialect,
    purpose: Purpose,
    open: Vec<*const Value>,
    depth: usize,
    remaining: usize,
}

pub fn example(root: &Value, schema: &Value, dialect: Dialect) -> Value {
    generate(root, schema, dialect, Purpose::Any)
}

pub fn request_example(root: &Value, schema: &Value, dialect: Dialect) -> Value {
    generate(root, schema, dialect, Purpose::Request)
}

fn generate(root: &Value, schema: &Value, dialect: Dialect, purpose: Purpose) -> Value {
    let mut generator = Generator {
        root,
        dialect,
        purpose,
        open: Vec::new(),
        depth: 0,
        remaining: MAX_NODES,
    };
    generator.value(schema).unwrap_or(Value::Null)
}

impl Generator<'_> {
    fn value(&mut self, schema: &Value) -> Option<Value> {
        if schema == &Value::Bool(false) || self.depth >= MAX_DEPTH || !self.spend(1) {
            return None;
        }
        let flattened = flatten::flatten(self.root, schema, self.dialect);
        if flattened.sources.iter().any(|source| self.open.contains(source)) {
            return None;
        }
        let opened = self.open.len();
        self.open.push(std::ptr::from_ref(schema));
        self.open.extend(&flattened.sources);
        self.depth += 1;
        let value = self.build(&flattened);
        self.depth -= 1;
        self.open.truncate(opened);
        value
    }

    fn build(&mut self, flattened: &Flattened) -> Option<Value> {
        let schema = &flattened.schema;
        if let Some(given) = given_value(schema) {
            return self.take(given, schema);
        }
        if let Some(alternatives) = alternatives(schema)
            && schema.get("properties").is_none()
        {
            return self.first_alternative(schema, alternatives);
        }
        match chosen_type(schema) {
            "object" => Some(self.object(flattened)),
            "array" => Some(self.array(schema)),
            "integer" => Some(scalars::integer(schema)),
            "number" => Some(scalars::number(schema)),
            "boolean" => Some(Value::Bool(true)),
            "null" => Some(Value::Null),
            _ => Some(scalars::text(schema)),
        }
    }

    fn take(&mut self, given: &Value, schema: &Value) -> Option<Value> {
        if !self.spend(count_nodes(given)) {
            return None;
        }
        let mut value = given.clone();
        if self.purpose == Purpose::Request {
            self.remove_read_only(schema, &mut value, MAX_DEPTH);
        }
        Some(value)
    }

    fn remove_read_only(&mut self, schema: &Value, value: &mut Value, depth: usize) {
        let Some(depth) = depth.checked_sub(1) else {
            return;
        };
        if !self.spend(1) {
            return;
        }
        let schema = flatten::flatten(self.root, schema, self.dialect).schema;
        match value {
            Value::Object(map) => {
                let Some(Value::Object(properties)) = schema.get("properties") else {
                    return;
                };
                for (name, property) in properties {
                    if self.is_read_only(property) {
                        map.shift_remove(name);
                    } else if let Some(member) = map.get_mut(name) {
                        self.remove_read_only(property, member, depth);
                    }
                }
            }
            Value::Array(items) => {
                if let Some(expected) = schema.get("items") {
                    for item in items {
                        self.remove_read_only(expected, item, depth);
                    }
                }
            }
            _ => {}
        }
    }

    fn is_read_only(&self, schema: &Value) -> bool {
        flatten::flatten(self.root, schema, self.dialect).schema.get("readOnly") == Some(&Value::Bool(true))
    }

    fn first_alternative(&mut self, schema: &Value, alternatives: &[Value]) -> Option<Value> {
        let preferred = alternatives.iter().filter(|member| declared_types(member) != ["null"]);
        for member in preferred {
            if let Some(mut value) = self.value(member) {
                flatten::set_discriminator(schema, member, &mut value);
                return Some(value);
            }
        }
        None
    }

    fn object(&mut self, flattened: &Flattened) -> Value {
        let schema = &flattened.schema;
        let mut object = Map::new();
        let properties = schema.get("properties").and_then(Value::as_object);
        for (name, property) in properties.into_iter().flatten().take(MAX_PROPERTIES) {
            if self.purpose == Purpose::Request && self.is_read_only(property) {
                continue;
            }
            if let Some(value) = self.value(property) {
                object.insert(name.clone(), value);
            }
        }
        if object.is_empty()
            && let Some(extra) = schema.get("additionalProperties").filter(|extra| extra.is_object())
            && let Some(value) = self.value(extra)
        {
            object.insert("key".to_owned(), value);
        }
        let mut value = Value::Object(object);
        if let Some(name) = &flattened.name {
            flatten::set_discriminator_name(schema, name, &mut value);
        }
        value
    }

    fn array(&mut self, schema: &Value) -> Value {
        let prefix = schema.get("prefixItems").and_then(Value::as_array);
        if let Some(prefix) = prefix {
            let items = prefix
                .iter()
                .take(MAX_PROPERTIES)
                .map_while(|member| self.value(member));
            return Value::Array(items.collect());
        }
        let minimum = schema.get("minItems").and_then(Value::as_u64).unwrap_or(1);
        let maximum = schema.get("maxItems").and_then(Value::as_u64).unwrap_or(u64::MAX);
        let count = minimum.max(1).min(maximum).min(MAX_ITEMS);
        let expected = schema.get("items").unwrap_or(&Value::Null);
        let expected = match expected.is_object() {
            true => expected,
            false => return Value::Array(Vec::new()),
        };
        let items = (0..count).map_while(|_| self.value(expected));
        Value::Array(items.collect())
    }

    fn spend(&mut self, amount: usize) -> bool {
        match self.remaining.checked_sub(amount) {
            Some(remaining) => {
                self.remaining = remaining;
                true
            }
            None => false,
        }
    }
}

fn given_value(schema: &Value) -> Option<&Value> {
    schema
        .get("example")
        .or_else(|| schema.get("examples").and_then(|examples| examples.get(0)))
        .or_else(|| schema.get("default"))
        .or_else(|| schema.get("const"))
        .or_else(|| {
            let values = schema.get("enum")?.as_array()?;
            values.iter().find(|value| !value.is_null()).or_else(|| values.first())
        })
}

fn alternatives(schema: &Value) -> Option<&[Value]> {
    ["oneOf", "anyOf"]
        .into_iter()
        .find_map(|keyword| schema.get(keyword)?.as_array())
        .map(Vec::as_slice)
}

fn chosen_type(schema: &Value) -> &str {
    let declared = match schema.get("type") {
        Some(Value::String(name)) => Some(name.as_str()),
        Some(Value::Array(names)) => names
            .iter()
            .filter_map(Value::as_str)
            .find(|name| *name != "null")
            .or_else(|| names.iter().find_map(Value::as_str)),
        _ => None,
    };
    let has = |keyword: &str| schema.get(keyword).is_some();
    declared.unwrap_or_else(|| {
        if has("properties") || has("additionalProperties") {
            "object"
        } else if has("items") || has("prefixItems") {
            "array"
        } else if has("minimum") || has("maximum") || has("multipleOf") {
            "number"
        } else {
            "string"
        }
    })
}

#[cfg(test)]
#[path = "../tests/example.rs"]
mod tests;
