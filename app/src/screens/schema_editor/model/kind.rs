use kitten_spec::OpenApiVersion;
use serde_json::{Map, Value};

pub type Schema = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    String,
    Integer,
    Number,
    Boolean,
    Object,
    Array,
}

impl Kind {
    pub const ALL: [Self; 6] = [
        Self::String,
        Self::Integer,
        Self::Number,
        Self::Boolean,
        Self::Object,
        Self::Array,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Object => "object",
            Self::Array => "array",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    pub fn accepts(self, value: &Value) -> bool {
        match self {
            Self::String => value.is_string(),
            Self::Integer => value.is_i64() || value.is_u64(),
            Self::Number => value.is_number(),
            Self::Boolean => value.is_boolean(),
            Self::Object => value.is_object(),
            Self::Array => value.is_array(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape<'a> {
    Link(&'a str),
    Fixed(bool),
    Described(&'a Schema),
    Unreadable,
}

impl<'a> Shape<'a> {
    pub fn of(schema: &'a Value) -> Self {
        match schema {
            Value::Bool(accepts) => Self::Fixed(*accepts),
            Value::Object(keywords) => match keywords.get("$ref") {
                Some(Value::String(reference)) => Self::Link(reference),
                Some(_) => Self::Unreadable,
                None => Self::Described(keywords),
            },
            _ => Self::Unreadable,
        }
    }
}

pub fn written_types(schema: &Schema) -> Vec<&str> {
    match schema.get("type") {
        Some(Value::String(name)) => vec![name],
        Some(Value::Array(names)) => names.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

pub fn value_types(schema: &Schema) -> Vec<&str> {
    let mut types = written_types(schema);
    types.retain(|name| *name != "null");
    types
}

pub fn kind_of(schema: &Schema) -> Option<Kind> {
    match value_types(schema).as_slice() {
        [only] => Kind::from_name(only),
        [] if schema.contains_key("type") => None,
        [] if schema.contains_key("properties") => Some(Kind::Object),
        [] if schema.contains_key("items") => Some(Kind::Array),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Combination {
    ExactlyOne,
    AtLeastOne,
    Every,
}

impl Combination {
    pub const ALL: [Self; 3] = [Self::ExactlyOne, Self::AtLeastOne, Self::Every];

    pub fn keyword(self) -> &'static str {
        match self {
            Self::ExactlyOne => "oneOf",
            Self::AtLeastOne => "anyOf",
            Self::Every => "allOf",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::ExactlyOne => "one of",
            Self::AtLeastOne => "any of",
            Self::Every => "all of",
        }
    }
}

pub fn combinations(schema: &Schema) -> impl Iterator<Item = (Combination, &[Value])> {
    Combination::ALL.into_iter().filter_map(|combination| {
        let members = schema.get(combination.keyword())?.as_array()?;
        Some((combination, members.as_slice()))
    })
}

pub fn is_nullable(schema: &Schema, version: OpenApiVersion) -> bool {
    match version {
        OpenApiVersion::V3_0 => schema.get("nullable") == Some(&Value::Bool(true)),
        OpenApiVersion::V3_1 => written_types(schema).contains(&"null"),
    }
}

pub fn has_flag(schema: &Schema, keyword: &str) -> bool {
    schema.get(keyword) == Some(&Value::Bool(true))
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/kind.rs"]
mod tests;
