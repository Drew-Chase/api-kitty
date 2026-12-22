use serde_json::{Map, Value, json};

const COMPOSITION: [&str; 6] = ["$ref", "allOf", "anyOf", "oneOf", "not", "const"];
const NULL: &str = "null";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SchemaChoice {
    Type(&'static str),
    Named(String),
}

impl SchemaChoice {
    pub const TYPES: [Self; 5] = [
        Self::Type("string"),
        Self::Type("integer"),
        Self::Type("number"),
        Self::Type("boolean"),
        Self::Type("object"),
    ];

    pub fn name(&self) -> &str {
        match self {
            Self::Type(name) => name,
            Self::Named(name) => name,
        }
    }

    fn fresh(&self) -> Value {
        match self {
            Self::Type(name) => json!({ "type": name }),
            Self::Named(name) => json!({ "$ref": reference_to(name) }),
        }
    }
}

pub fn reference_to(name: &str) -> String {
    let escaped = name.replace('~', "~0").replace('/', "~1");
    let mut reference = "#/components/schemas/".to_owned();
    for byte in escaped.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' | b'~' => reference.push(byte.into()),
            other => reference.push_str(&format!("%{other:02X}")),
        }
    }
    reference
}

pub fn choose(current: Option<&Value>, choice: &SchemaChoice, as_list: bool, is_3_0: bool) -> Value {
    let list_items = current.filter(|current| is_list(current));
    match (as_list, list_items) {
        (true, Some(list)) => {
            let mut list = list.clone();
            list["items"] = choose_single(list.get("items"), choice, is_3_0);
            list
        }
        (true, None) => with_extras(json!({ "type": "array", "items": choice.fresh() }), current, is_3_0),
        (false, Some(_)) => with_extras(choice.fresh(), current, is_3_0),
        (false, None) => choose_single(current, choice, is_3_0),
    }
}

fn choose_single(current: Option<&Value>, choice: &SchemaChoice, is_3_0: bool) -> Value {
    let simple = current.filter(|current| is_simple(current));
    match (choice, simple) {
        (SchemaChoice::Type(name), Some(simple)) => {
            let mut schema = simple.clone();
            schema["type"] = match type_list(simple).is_some_and(|types| types.contains(&NULL)) {
                true => json!([name, NULL]),
                false => json!(name),
            };
            schema
        }
        _ => with_extras(choice.fresh(), current, is_3_0),
    }
}

fn with_extras(mut schema: Value, current: Option<&Value>, is_3_0: bool) -> Value {
    let is_reference = schema.get("$ref").is_some();
    let is_kept = |name: &str| name.starts_with("x-") || (name == "description" && !(is_3_0 && is_reference));
    let entries = current.and_then(Value::as_object).into_iter().flatten();
    for (name, value) in entries.filter(|(name, _)| is_kept(name)) {
        schema[name] = value.clone();
    }
    schema
}

fn is_simple(schema: &Value) -> bool {
    let has = |entries: &Map<String, Value>, names: &[&str]| names.iter().any(|name| entries.contains_key(*name));
    let holds_others = |entries| has(entries, &COMPOSITION) || has(entries, &["properties", "items"]);
    schema.as_object().is_some_and(|entries| !holds_others(entries))
}

pub fn is_list(schema: &Value) -> bool {
    let is_composed = COMPOSITION.iter().any(|name| schema.get(name).is_some());
    let types = type_list(schema).unwrap_or_default();
    !is_composed && types.contains(&"array")
}

fn type_list(schema: &Value) -> Option<Vec<&str>> {
    match schema.get("type")? {
        Value::String(name) => Some(vec![name]),
        Value::Array(names) => Some(names.iter().filter_map(Value::as_str).collect()),
        _ => None,
    }
}

pub fn may_be_null(schema: &Value) -> Option<bool> {
    let types = type_list(schema)?;
    let is_composed = COMPOSITION.iter().any(|name| schema.get(name).is_some());
    let is_only_null = types == [NULL];
    let is_nullable = types.contains(&NULL) || schema.get("nullable") == Some(&Value::Bool(true));
    (!is_composed && !is_only_null).then_some(is_nullable)
}

pub fn with_null(schema: &Value, on: bool, is_3_0: bool) -> Value {
    let mut changed = schema.clone();
    let Some(entries) = changed.as_object_mut() else {
        return changed;
    };
    if is_3_0 && on {
        entries.insert("nullable".to_owned(), Value::Bool(true));
        return changed;
    }
    let mut types = type_list(schema).unwrap_or_default();
    types.retain(|name| *name != NULL);
    if on {
        types.push(NULL);
    }
    let written = match types.as_slice() {
        [only] => json!(only),
        several => json!(several),
    };
    entries.insert("type".to_owned(), written);
    entries.shift_remove("nullable");
    changed
}

pub fn referenced_schema(schema: &Value) -> Option<String> {
    let target = |schema: &Value| {
        let name = schema.get("$ref")?.as_str()?.strip_prefix("#/components/schemas/")?;
        (!name.contains('/')).then(|| name.replace("~1", "/").replace("~0", "~"))
    };
    target(schema).or_else(|| target(schema.get("items")?))
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/schema.rs"]
mod tests;
