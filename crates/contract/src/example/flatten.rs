use serde_json::{Map, Value};

use crate::dialect::Dialect;
use crate::refs;

const MAX_MEMBERS: usize = 64;

pub(super) struct Flattened {
    pub(super) schema: Value,
    pub(super) sources: Vec<*const Value>,
    pub(super) name: Option<String>,
}

pub(super) fn flatten(root: &Value, schema: &Value, dialect: Dialect) -> Flattened {
    let mut flattened = Flattened {
        schema: Value::Null,
        sources: Vec::new(),
        name: refs::reference_of(schema).map(refs::name_of),
    };
    let mut merged = Map::new();
    let mut pending = vec![schema];
    let mut visited = 0;
    while let Some(next) = pending.pop() {
        visited += 1;
        if visited > MAX_MEMBERS {
            break;
        }
        let Value::Object(map) = next else {
            continue;
        };
        let reference = refs::reference_of(next);
        if let Some(target) = reference.and_then(|reference| refs::lookup(root, reference)) {
            let source = std::ptr::from_ref(target);
            if !flattened.sources.contains(&source) {
                flattened.sources.push(source);
                pending.push(target);
            }
        }
        if reference.is_some() && dialect == Dialect::OpenApi3_0 {
            continue;
        }
        merge(&mut merged, map);
        if let Some(Value::Array(members)) = map.get("allOf") {
            pending.extend(members.iter().take(MAX_MEMBERS).rev());
        }
    }
    flattened.schema = Value::Object(merged);
    flattened
}

fn merge(into: &mut Map<String, Value>, from: &Map<String, Value>) {
    for (keyword, value) in from {
        match (keyword.as_str(), into.get_mut(keyword), value) {
            ("$ref" | "allOf", _, _) => {}
            ("properties", Some(Value::Object(existing)), Value::Object(added)) => {
                for (name, property) in added {
                    existing.insert(name.clone(), property.clone());
                }
            }
            (_, Some(_), _) => {}
            (_, None, _) => {
                into.insert(keyword.clone(), value.clone());
            }
        }
    }
}

pub(super) fn set_discriminator(schema: &Value, member: &Value, value: &mut Value) {
    if let Some(reference) = refs::reference_of(member) {
        set_discriminator_name(schema, &refs::name_of(reference), value);
    }
}

pub(super) fn set_discriminator_name(schema: &Value, name: &str, value: &mut Value) {
    let Some(discriminator) = schema.get("discriminator") else {
        return;
    };
    let Some(property) = discriminator.get("propertyName").and_then(Value::as_str) else {
        return;
    };
    let Value::Object(object) = value else {
        return;
    };
    let mapped = discriminator
        .get("mapping")
        .and_then(Value::as_object)
        .and_then(|mapping| {
            mapping
                .iter()
                .find(|(_, target)| target.as_str().is_some_and(|target| refs::name_of(target) == name))
        })
        .map(|(key, _)| key.as_str());
    object.insert(property.to_owned(), mapped.unwrap_or(name).into());
}

#[cfg(test)]
#[path = "../../tests/example/flatten.rs"]
mod tests;
