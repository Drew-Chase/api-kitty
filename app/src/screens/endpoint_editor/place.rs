use kitten_spec::{Document, OpenApiVersion, Pointer};
use serde_json::Value;

use crate::state::OperationKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Level {
    Endpoint,
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParameterId {
    pub level: Level,
    pub index: usize,
    pub name: String,
    pub location: String,
}

impl ParameterId {
    pub fn is_same_parameter(&self, other: &Self) -> bool {
        self.level == other.level && self.name == other.name && self.location == other.location
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    Endpoint,
    Parameter(ParameterId),
    Body,
    Response(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub key: OperationKey,
    pub part: Part,
}

impl Place {
    pub fn new(key: &OperationKey, part: Part) -> Self {
        Self { key: key.clone(), part }
    }

    pub fn written_at(&self, spec: &Document) -> Option<Pointer> {
        let endpoint = endpoint_at(spec, &self.key)?;
        let at = match &self.part {
            Part::Endpoint => endpoint,
            Part::Parameter(id) => return parameter_at(spec, &self.key, id),
            Part::Body => endpoint.child("requestBody"),
            Part::Response(status) => endpoint.child("responses").child(status),
        };
        spec.get(&at).map(|_| at)
    }

    pub fn resolved_at(&self, spec: &Document) -> Option<Pointer> {
        let (at, _) = spec.resolve(&self.written_at(spec)?)?;
        Some(at)
    }

    pub fn field_at(&self, spec: &Document, field: &str) -> Option<Pointer> {
        let written = self.written_at(spec)?;
        if overrides_reference(spec, &written, field) {
            return Some(written.child(field));
        }
        Some(spec.resolve(&written)?.0.child(field))
    }

    pub fn read(&self, spec: &Document, field: &str) -> Option<Value> {
        spec.get(&self.field_at(spec, field)?).cloned()
    }
}

fn overrides_reference(spec: &Document, written: &Pointer, field: &str) -> bool {
    let has_override = |value: &Value| value.get("$ref").is_some() && value.get(field).is_some();
    !is_3_0(spec) && matches!(field, "summary" | "description") && spec.get(written).is_some_and(has_override)
}

pub fn is_3_0(spec: &Document) -> bool {
    spec.version() == Some(OpenApiVersion::V3_0)
}

pub fn path_at(key: &OperationKey) -> Pointer {
    Pointer::root().child("paths").child(&key.path)
}

pub fn endpoint_at(spec: &Document, key: &OperationKey) -> Option<Pointer> {
    let (item, value) = spec.resolve(&path_at(key))?;
    let method = key.method.key();
    value.get(method)?.is_object().then(|| item.child(method))
}

pub fn parameters_at(spec: &Document, key: &OperationKey, level: Level) -> Option<Pointer> {
    let endpoint = endpoint_at(spec, key)?;
    let owner = match level {
        Level::Endpoint => endpoint,
        Level::Path => endpoint.parent()?,
    };
    Some(owner.child("parameters"))
}

pub fn parameters_in(spec: &Document, list: &Pointer, level: Level) -> Vec<ParameterId> {
    let count = spec.get(list).and_then(Value::as_array).map_or(0, Vec::len);
    (0..count).map(|index| identity(spec, list, level, index)).collect()
}

fn identity(spec: &Document, list: &Pointer, level: Level, index: usize) -> ParameterId {
    let resolved = spec.resolve(&list.child(index)).map(|(_, value)| value);
    let text = |field| {
        let value = resolved.and_then(|value| value.get(field)).and_then(Value::as_str);
        value.unwrap_or_default().to_owned()
    };
    ParameterId {
        level,
        index,
        name: text("name"),
        location: text("in"),
    }
}

fn parameter_at(spec: &Document, key: &OperationKey, wanted: &ParameterId) -> Option<Pointer> {
    let list = parameters_at(spec, key, wanted.level)?;
    let expected = list.child(wanted.index);
    if spec.get(&expected).is_some() && identity(spec, &list, wanted.level, wanted.index) == *wanted {
        return Some(expected);
    }
    let parameters = parameters_in(spec, &list, wanted.level);
    let moved = parameters.iter().find(|id| id.is_same_parameter(wanted));
    let moved = moved.filter(|_| !wanted.name.is_empty())?;
    Some(list.child(moved.index))
}

pub fn shared_name(written: &Pointer, resolved: &Pointer) -> Option<String> {
    if resolved.starts_with(written) {
        return None;
    }
    match resolved.segments() {
        [components, _, name, ..] if components == "components" => Some(name.clone()),
        _ => Some(resolved.to_string()),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/place.rs"]
mod tests;
