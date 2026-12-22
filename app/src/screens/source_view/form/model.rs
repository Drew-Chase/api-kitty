use kitten_spec::{Document, Method, Pointer};
use serde_json::Value;

use super::entries::{self, Group};
use crate::screens::source_view::subject::{Kind, Subject};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Line,
    Paragraph,
    Flag,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldSpec {
    pub label: &'static str,
    pub pointer: Pointer,
    pub kind: FieldKind,
    pub value: String,
    pub present: bool,
    pub keeps_empty: bool,
}

#[derive(Debug, PartialEq)]
pub enum Write {
    Set(Value),
    Remove,
}

#[derive(Debug)]
pub struct Form {
    pub method: Option<Method>,
    pub title: String,
    pub is_shared: bool,
    pub fields: Vec<FieldSpec>,
    pub groups: Vec<Group>,
}

impl FieldSpec {
    pub fn write_for(&self, typed: &str) -> Option<Write> {
        if typed == self.value {
            return None;
        }
        match self.kind {
            FieldKind::Flag => Some(Write::Set(Value::Bool(typed == "true"))),
            _ if !typed.is_empty() || self.keeps_empty => Some(Write::Set(Value::from(typed))),
            _ => self.present.then_some(Write::Remove),
        }
    }
}

struct Node<'a> {
    value: &'a Value,
    pointer: Pointer,
    fields: Vec<FieldSpec>,
}

impl Node<'_> {
    fn add(&mut self, key: &str, label: &'static str, kind: FieldKind, keeps_empty: bool) {
        let written = self.value.get(key);
        let value = match (kind, written) {
            (FieldKind::Flag, None) => Some("false".to_owned()),
            (FieldKind::Flag, Some(Value::Bool(flag))) => Some(flag.to_string()),
            (_, None) => Some(String::new()),
            (_, Some(Value::String(text))) => Some(text.clone()),
            _ => None,
        };
        let Some(value) = value else { return };
        let kind = match kind {
            FieldKind::Line if value.contains('\n') => FieldKind::Paragraph,
            other => other,
        };
        self.fields.push(FieldSpec {
            label,
            pointer: self.pointer.child(key),
            kind,
            value,
            present: written.is_some(),
            keeps_empty,
        });
    }

    fn line(&mut self, key: &str, label: &'static str) {
        self.add(key, label, FieldKind::Line, false);
    }

    fn required_line(&mut self, key: &str, label: &'static str) {
        self.add(key, label, FieldKind::Line, true);
    }

    fn paragraph(&mut self, key: &str, label: &'static str) {
        self.add(key, label, FieldKind::Paragraph, false);
    }

    fn flag(&mut self, key: &str, label: &'static str) {
        self.add(key, label, FieldKind::Flag, false);
    }
}

pub fn build(spec: &Document, subject: &Subject) -> Option<Form> {
    let (pointer, value, is_shared) = match spec.get(&subject.pointer) {
        Some(value) if value.get("$ref").is_some() && subject.kind != Kind::Schema => {
            let (pointer, value) = spec.resolve(&subject.pointer)?;
            (pointer, value, true)
        }
        Some(value) => (subject.pointer.clone(), value, false),
        None => return None,
    };
    value.as_object()?;
    let mut node = Node {
        value,
        pointer,
        fields: Vec::new(),
    };
    add_fields(subject.kind, &mut node);
    Some(Form {
        method: method_of(subject),
        title: title_of(subject, &node),
        is_shared,
        groups: entries::groups(spec, subject.kind, &node.pointer, node.value),
        fields: node.fields,
    })
}

fn add_fields(kind: Kind, node: &mut Node) {
    match kind {
        Kind::Operation => {
            node.line("summary", "Summary");
            node.line("operationId", "Operation ID");
        }
        Kind::PathItem => {
            node.line("summary", "Summary");
            node.paragraph("description", "Description");
        }
        Kind::Info => {
            node.required_line("title", "Title");
            node.required_line("version", "Version");
            node.paragraph("description", "Description");
        }
        Kind::Server => {
            node.required_line("url", "URL");
            node.line("description", "Description");
        }
        Kind::Parameter => {
            node.required_line("name", "Name");
            node.paragraph("description", "Description");
            node.flag("required", "Required");
            node.flag("deprecated", "Deprecated");
        }
        Kind::RequestBody => {
            node.paragraph("description", "Description");
            node.flag("required", "Required");
        }
        Kind::Response => node.add("description", "Description", FieldKind::Paragraph, true),
        Kind::Schema => add_schema_fields(node),
        Kind::Tag | Kind::SecurityScheme => node.paragraph("description", "Description"),
    }
}

fn add_schema_fields(node: &mut Node) {
    if node.value.get("$ref").is_some() {
        return;
    }
    node.line("title", "Title");
    node.paragraph("description", "Description");
    node.line("format", "Format");
    node.flag("deprecated", "Deprecated");
}

fn method_of(subject: &Subject) -> Option<Method> {
    match subject.kind {
        Kind::Operation => subject.pointer.last().and_then(Method::from_key),
        _ => None,
    }
}

fn title_of(subject: &Subject, node: &Node) -> String {
    let last = subject.pointer.last().unwrap_or_default();
    let named = |key: &str| node.value.get(key).and_then(Value::as_str).unwrap_or(last).to_owned();
    match subject.kind {
        Kind::Operation => {
            let segments = subject.pointer.segments();
            segments.get(1).cloned().unwrap_or_default()
        }
        Kind::PathItem => last.to_owned(),
        Kind::Info => "API details".to_owned(),
        Kind::Server => "Server".to_owned(),
        Kind::Tag => format!("Tag {}", named("name")),
        Kind::Parameter => format!("Parameter {}", named("name")),
        Kind::RequestBody => "Request body".to_owned(),
        Kind::Response => format!("Response {last}"),
        Kind::Schema => format!("Schema {last}"),
        Kind::SecurityScheme => format!("Security scheme {last}"),
    }
}

#[cfg(test)]
#[path = "../../../../tests/screens/source_view/form/model.rs"]
mod tests;
