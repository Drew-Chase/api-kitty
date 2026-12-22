use kitten_contract::type_label;
use kitten_spec::{Document, Pointer};
use serde_json::Value;

use super::edits::content::SchemaHolder;
use super::edits::security::SecurityMode;
use super::place::{Level, ParameterId, Part, Place, endpoint_at, parameters_at, parameters_in, path_at, shared_name};
use super::schema::{may_be_null, referenced_schema};
use crate::state::OperationKey;

const LONGEST_LABEL: usize = 200;
const BROKEN_REFERENCE: &str = "This points to something that isn't in this file.";
const INCOMPLETE_PARAMETER: &str = "This parameter has no name or location.";

#[derive(Clone, Debug, PartialEq)]
pub struct FormModel {
    pub key: OperationKey,
    pub shared_path: Option<String>,
    pub deprecated: bool,
    pub tags: Vec<String>,
    pub parameters: Vec<ParameterRow>,
    pub body: Option<BodyRow>,
    pub responses: Vec<ResponseRow>,
    pub security: SecurityRow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParameterRow {
    pub id: ParameterId,
    pub shared: Option<String>,
    pub problem: Option<&'static str>,
    pub required: bool,
    pub schema: SchemaRow,
    pub example: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SchemaRow {
    pub holder: SchemaHolder,
    pub label: String,
    pub referenced: Option<String>,
    pub may_be_null: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContentRow {
    pub name: String,
    pub schema: SchemaRow,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BodyRow {
    pub shared: Option<String>,
    pub problem: Option<&'static str>,
    pub required: bool,
    pub content: Vec<ContentRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResponseRow {
    pub status: String,
    pub shared: Option<String>,
    pub problem: Option<&'static str>,
    pub description: String,
    pub content: Vec<ContentRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SecurityRow {
    pub mode: SecurityMode,
    pub written: Option<Value>,
    pub inherited: Option<Value>,
    pub choices: Vec<Vec<SchemeUse>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchemeUse {
    pub name: String,
    pub scopes: Vec<String>,
}

impl FormModel {
    pub fn read(spec: &Document, key: &OperationKey) -> Option<Self> {
        let at = endpoint_at(spec, key)?;
        let endpoint = spec.get(&at)?;
        let reader = Reader { spec, key };
        Some(Self {
            key: key.clone(),
            shared_path: shared_name(&path_at(key), &at),
            deprecated: is_on(endpoint, "deprecated"),
            tags: texts(endpoint.get("tags")),
            parameters: reader.parameters(),
            body: endpoint.get("requestBody").map(|_| reader.body()),
            responses: reader.responses(endpoint),
            security: security(spec, endpoint),
        })
    }

    pub fn parameter(&self, id: &ParameterId) -> Option<&ParameterRow> {
        self.parameters.iter().find(|row| row.id.is_same_parameter(id))
    }

    pub fn response(&self, status: &str) -> Option<&ResponseRow> {
        self.responses.iter().find(|row| row.status == status)
    }

    pub fn follow_parameter(&self, before: &Self, id: &ParameterId) -> Option<ParameterId> {
        if let Some(row) = self.parameter(id) {
            return Some(row.id.clone());
        }
        let place = before.parameters.iter().position(|row| row.id.is_same_parameter(id))?;
        let row = self.parameters.get(place)?;
        let is_renamed = self.parameters.len() == before.parameters.len() && before.parameter(&row.id).is_none();
        (is_renamed && row.id.level == id.level).then(|| row.id.clone())
    }

    pub fn follow_response(&self, before: &Self, status: &str) -> Option<String> {
        if self.response(status).is_some() {
            return Some(status.to_owned());
        }
        let place = before.responses.iter().position(|row| row.status == status)?;
        let row = self.responses.get(place)?;
        let is_renamed = self.responses.len() == before.responses.len() && before.response(&row.status).is_none();
        is_renamed.then(|| row.status.clone())
    }
}

struct Reader<'a> {
    spec: &'a Document,
    key: &'a OperationKey,
}

struct Resolved<'a> {
    shared: Option<String>,
    problem: Option<&'static str>,
    value: &'a Value,
}

impl<'a> Reader<'a> {
    fn resolve(&self, written: &Pointer) -> Resolved<'a> {
        match self.spec.resolve(written) {
            Some((at, value)) => Resolved {
                shared: shared_name(written, &at),
                problem: None,
                value,
            },
            None => Resolved {
                shared: None,
                problem: Some(BROKEN_REFERENCE),
                value: &Value::Null,
            },
        }
    }

    fn parameters(&self) -> Vec<ParameterRow> {
        let mut rows = self.parameters_of(Level::Path);
        let own = self.parameters_of(Level::Endpoint);
        rows.retain(|row| {
            let replaces = |other: &ParameterRow| other.id.name == row.id.name && other.id.location == row.id.location;
            row.id.name.is_empty() || !own.iter().any(replaces)
        });
        rows.extend(own);
        rows
    }

    fn parameters_of(&self, level: Level) -> Vec<ParameterRow> {
        let Some(list) = parameters_at(self.spec, self.key, level) else {
            return Vec::new();
        };
        let ids = parameters_in(self.spec, &list, level);
        ids.into_iter()
            .map(|id| self.parameter(&list.child(id.index), id))
            .collect()
    }

    fn parameter(&self, written: &Pointer, id: ParameterId) -> ParameterRow {
        let Resolved { shared, problem, value } = self.resolve(written);
        let is_incomplete = id.name.is_empty() || id.location.is_empty();
        let holder = SchemaHolder {
            place: Place::new(self.key, Part::Parameter(id.clone())),
            content_type: None,
        };
        let schema = holder.read(self.spec);
        let example = value.get("example").or_else(|| schema?.get("example"));
        ParameterRow {
            shared,
            problem: problem.or(is_incomplete.then_some(INCOMPLETE_PARAMETER)),
            required: is_on(value, "required") || id.location == "path",
            example: example.map(short_text).unwrap_or_default(),
            schema: self.schema(holder, schema),
            id,
        }
    }

    fn body(&self) -> BodyRow {
        let place = Place::new(self.key, Part::Body);
        let written = place.written_at(self.spec).unwrap_or_default();
        let Resolved { shared, problem, value } = self.resolve(&written);
        BodyRow {
            shared,
            problem,
            required: is_on(value, "required"),
            content: self.content(&place, value),
        }
    }

    fn responses(&self, endpoint: &Value) -> Vec<ResponseRow> {
        let statuses = endpoint.get("responses").and_then(Value::as_object);
        let statuses = statuses.into_iter().flat_map(|entries| entries.keys());
        let statuses = statuses.filter(|status| !status.starts_with("x-"));
        statuses.map(|status| self.response(status)).collect()
    }

    fn response(&self, status: &str) -> ResponseRow {
        let place = Place::new(self.key, Part::Response(status.to_owned()));
        let written = place.written_at(self.spec).unwrap_or_default();
        let Resolved { shared, problem, value } = self.resolve(&written);
        let description = place.field_at(self.spec, "description");
        let description = description.and_then(|at| self.spec.get(&at));
        ResponseRow {
            status: status.to_owned(),
            shared,
            problem,
            description: description.map(short_text).unwrap_or_default(),
            content: self.content(&place, value),
        }
    }

    fn content(&self, place: &Place, owner: &Value) -> Vec<ContentRow> {
        let entries = owner.get("content").and_then(Value::as_object).into_iter().flatten();
        entries
            .map(|(name, media_type)| {
                let holder = SchemaHolder {
                    place: place.clone(),
                    content_type: Some(name.clone()),
                };
                ContentRow {
                    name: name.clone(),
                    schema: self.schema(holder, media_type.get("schema")),
                }
            })
            .collect()
    }

    fn schema(&self, holder: SchemaHolder, schema: Option<&Value>) -> SchemaRow {
        let label = schema.map_or_else(|| "any".to_owned(), |schema| type_label(self.spec.value(), schema));
        SchemaRow {
            holder,
            label: shorten(&label),
            referenced: schema.and_then(referenced_schema),
            may_be_null: schema.and_then(may_be_null),
        }
    }
}

fn security(spec: &Document, endpoint: &Value) -> SecurityRow {
    let written = endpoint.get("security").cloned();
    let inherited = spec.value().get("security").cloned();
    let shown = written.as_ref().or(inherited.as_ref()).and_then(Value::as_array);
    let choices = shown.into_iter().flatten().map(|choice| {
        let schemes = choice.as_object().into_iter().flatten();
        let schemes = schemes.map(|(name, scopes)| SchemeUse {
            name: name.clone(),
            scopes: texts(Some(scopes)),
        });
        schemes.collect()
    });
    SecurityRow {
        mode: SecurityMode::of(written.as_ref()),
        choices: choices.collect(),
        written,
        inherited,
    }
}

fn is_on(owner: &Value, field: &str) -> bool {
    owner.get(field) == Some(&Value::Bool(true))
}

fn texts(list: Option<&Value>) -> Vec<String> {
    let items = list.and_then(Value::as_array).into_iter().flatten();
    items.filter_map(Value::as_str).map(str::to_owned).collect()
}

fn short_text(value: &Value) -> String {
    match value {
        Value::String(text) => shorten(text),
        Value::Array(_) => "[ ... ]".to_owned(),
        Value::Object(_) => "{ ... }".to_owned(),
        other => other.to_string(),
    }
}

pub fn shorten(text: &str) -> String {
    let line = text.lines().next().unwrap_or_default();
    match line.char_indices().nth(LONGEST_LABEL) {
        Some((end, _)) => format!("{}...", &line[..end]),
        None => line.to_owned(),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/model.rs"]
mod tests;
