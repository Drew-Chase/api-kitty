use kitten_contract::type_label;
use kitten_spec::{Document, Method, Pointer};
use serde_json::{Map, Value};

use crate::screens::source_view::subject::Kind;

const MOST_ENTRIES: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub enum Tag {
    Schema { name: String, target: Pointer },
    Missing(String),
    Lock { name: String, target: Pointer },
    Plain(String),
}

#[derive(Debug, Default, PartialEq)]
pub struct Entry {
    pub status: Option<String>,
    pub method: Option<Method>,
    pub text: String,
    pub detail: String,
    pub tags: Vec<Tag>,
    pub target: Option<Pointer>,
    pub is_required: bool,
}

#[derive(Debug, PartialEq)]
pub struct Group {
    pub title: &'static str,
    pub entries: Vec<Entry>,
    pub hidden: usize,
}

impl Group {
    fn new(title: &'static str, entries: impl Iterator<Item = Entry>) -> Option<Self> {
        let mut entries = entries.fuse();
        let shown: Vec<Entry> = entries.by_ref().take(MOST_ENTRIES).collect();
        let hidden = entries.count();
        (!shown.is_empty()).then_some(Self {
            title,
            entries: shown,
            hidden,
        })
    }
}

pub fn groups(spec: &Document, kind: Kind, at: &Pointer, value: &Value) -> Vec<Group> {
    let groups = match kind {
        Kind::Operation => vec![
            parameters(spec, at, value),
            request_body(spec, at, value),
            responses(spec, at, value),
            security(spec, value),
        ],
        Kind::PathItem => vec![operations(at, value), parameters(spec, at, value)],
        Kind::Parameter => vec![details(spec, at, value)],
        Kind::RequestBody | Kind::Response => vec![content(spec, at, value)],
        Kind::Schema => vec![schema_details(spec, at, value), properties(spec, at, value)],
        Kind::SecurityScheme => vec![scheme_details(value)],
        Kind::Info | Kind::Server | Kind::Tag => Vec::new(),
    };
    groups.into_iter().flatten().collect()
}

fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn entries_of<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    value.get(key).and_then(Value::as_object).into_iter().flatten()
}

fn followed<'a>(spec: &'a Document, at: &Pointer, value: &'a Value) -> (Pointer, &'a Value) {
    let resolved = value.get("$ref").and_then(|_| spec.resolve(at));
    resolved.unwrap_or_else(|| (at.clone(), value))
}

fn reference_name(reference: &str) -> String {
    let name = reference.rsplit('/').next().unwrap_or(reference);
    name.replace("~1", "/").replace("~0", "~")
}

fn schema_tag(spec: &Document, at: &Pointer, schema: &Value) -> Tag {
    let Some(reference) = schema.get("$ref").and_then(Value::as_str) else {
        return Tag::Schema {
            name: type_label(spec.value(), schema),
            target: at.clone(),
        };
    };
    match spec.resolve(at) {
        Some((target, _)) => Tag::Schema {
            name: reference_name(reference),
            target,
        },
        None => Tag::Missing(reference_name(reference)),
    }
}

fn media_types<'a>(spec: &'a Document, at: &Pointer, value: &'a Value) -> impl Iterator<Item = (Tag, &'a String)> {
    let content = at.child("content");
    entries_of(value, "content").filter_map(move |(media_type, media)| {
        let schema = media.get("schema")?;
        let at = content.child(media_type).child("schema");
        Some((schema_tag(spec, &at, schema), media_type))
    })
}

fn content(spec: &Document, at: &Pointer, value: &Value) -> Option<Group> {
    let rows = media_types(spec, at, value).map(|(tag, media_type)| Entry {
        detail: media_type.clone(),
        tags: vec![tag],
        ..Entry::default()
    });
    Group::new("Content", rows)
}

fn request_body(spec: &Document, at: &Pointer, operation: &Value) -> Option<Group> {
    let body = operation.get("requestBody")?;
    let (at, body) = followed(spec, &at.child("requestBody"), body);
    let mut group = content(spec, &at, body)?;
    group.title = "Request body";
    Some(group)
}

fn responses(spec: &Document, at: &Pointer, operation: &Value) -> Option<Group> {
    let responses = at.child("responses");
    let rows = entries_of(operation, "responses").map(|(status, written)| {
        let written_at = responses.child(status);
        let (at, response) = followed(spec, &written_at, written);
        Entry {
            status: Some(status.clone()),
            text: text_of(response, "description").to_owned(),
            tags: media_types(spec, &at, response).map(|(tag, _)| tag).take(1).collect(),
            target: Some(written_at),
            ..Entry::default()
        }
    });
    Group::new("Responses", rows)
}

fn security(spec: &Document, operation: &Value) -> Option<Group> {
    let written = operation.get("security").or_else(|| spec.value().get("security"));
    let requirements = written.and_then(Value::as_array).into_iter().flatten();
    let schemes = requirements.filter_map(Value::as_object).flat_map(Map::keys);
    let tags: Vec<Tag> = schemes
        .take(MOST_ENTRIES)
        .map(|name| Tag::Lock {
            name: name.clone(),
            target: Pointer::root().child("components").child("securitySchemes").child(name),
        })
        .collect();
    let entry = Entry {
        text: if tags.is_empty() {
            "No authentication".to_owned()
        } else {
            String::new()
        },
        tags,
        ..Entry::default()
    };
    Group::new("Security", std::iter::once(entry))
}

fn parameters(spec: &Document, at: &Pointer, owner: &Value) -> Option<Group> {
    let list = at.child("parameters");
    let written = owner.get("parameters").and_then(Value::as_array).into_iter().flatten();
    let rows = written.enumerate().map(|(index, parameter)| {
        let written_at = list.child(index);
        let (_, parameter) = followed(spec, &written_at, parameter);
        Entry {
            text: text_of(parameter, "name").to_owned(),
            detail: format!("in {}", text_of(parameter, "in")),
            target: Some(written_at),
            is_required: parameter.get("required") == Some(&Value::Bool(true)),
            ..Entry::default()
        }
    });
    Group::new("Parameters", rows)
}

fn operations(at: &Pointer, path_item: &Value) -> Option<Group> {
    let written = path_item.as_object().into_iter().flatten();
    let rows = written.filter_map(|(key, operation)| {
        Some(Entry {
            method: Some(Method::from_key(key)?),
            text: text_of(operation, "summary").to_owned(),
            target: Some(at.child(key)),
            ..Entry::default()
        })
    });
    Group::new("Operations", rows)
}

fn plain_tags(tags: Vec<Tag>) -> Option<Group> {
    let entry = Entry {
        tags,
        ..Entry::default()
    };
    Group::new("Details", (!entry.tags.is_empty()).then_some(entry).into_iter())
}

fn details(spec: &Document, at: &Pointer, parameter: &Value) -> Option<Group> {
    let place = text_of(parameter, "in");
    let location = (!place.is_empty()).then(|| Tag::Plain(format!("In {place}")));
    let schema = parameter.get("schema");
    let kind = schema.map(|schema| schema_tag(spec, &at.child("schema"), schema));
    plain_tags(location.into_iter().chain(kind).collect())
}

fn schema_details(spec: &Document, at: &Pointer, schema: &Value) -> Option<Group> {
    let tag = if schema.get("$ref").is_some() {
        schema_tag(spec, at, schema)
    } else {
        Tag::Plain(type_label(spec.value(), schema))
    };
    plain_tags(vec![tag])
}

fn scheme_details(scheme: &Value) -> Option<Group> {
    let kinds = ["type", "scheme", "in", "name"].iter().map(|key| text_of(scheme, key));
    plain_tags(
        kinds
            .filter(|text| !text.is_empty())
            .map(|text| Tag::Plain(text.to_owned()))
            .collect(),
    )
}

fn properties(spec: &Document, at: &Pointer, schema: &Value) -> Option<Group> {
    let required = schema.get("required").and_then(Value::as_array);
    let list = at.child("properties");
    let rows = entries_of(schema, "properties").map(|(name, property)| Entry {
        text: name.clone(),
        detail: type_label(spec.value(), property),
        target: Some(list.child(name)),
        is_required: required.is_some_and(|names| names.iter().any(|item| item.as_str() == Some(name))),
        ..Entry::default()
    });
    Group::new("Properties", rows)
}
