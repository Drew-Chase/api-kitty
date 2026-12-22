use kitten_spec::OpenApiVersion;
use serde_json::Value;

use crate::screens::schema_editor::model::kind::{Kind, Schema, Shape, kind_of};
use crate::screens::schema_editor::model::value::Entry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldTarget {
    Name,
    Keyword(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldInfo {
    pub target: FieldTarget,
    pub title: &'static str,
    pub placeholder: &'static str,
    pub entry: Entry,
}

const fn keyword(name: &'static str, title: &'static str, placeholder: &'static str, entry: Entry) -> FieldInfo {
    FieldInfo {
        target: FieldTarget::Keyword(name),
        title,
        placeholder,
        entry,
    }
}

const NAME: FieldInfo = FieldInfo {
    target: FieldTarget::Name,
    title: "Name",
    placeholder: "",
    entry: Entry::Text,
};

pub const DESCRIPTION: &str = "description";
pub const DEFAULT: &str = "default";
pub const FORMAT: &str = "format";

pub fn fields_for(schema: &Value, version: OpenApiVersion, has_name: bool) -> Vec<FieldInfo> {
    let mut fields = Vec::new();
    if has_name {
        fields.push(NAME);
    }
    let about = keyword(DESCRIPTION, "Description", "What this holds", Entry::Text);
    match Shape::of(schema) {
        Shape::Described(schema) => {
            let kind = kind_of(schema);
            let entry = Entry::for_kind(kind);
            if has_text_default(schema, kind) {
                fields.push(keyword(DEFAULT, "Default", "No default", entry));
            }
            if matches!(kind, Some(Kind::String | Kind::Integer | Kind::Number)) {
                fields.push(keyword(FORMAT, "Format", format_hint(kind), Entry::Text));
            }
            fields.push(about);
            fields.extend(limits(kind, entry, version));
        }
        Shape::Link(_) if version == OpenApiVersion::V3_1 => fields.push(about),
        _ => {}
    }
    fields
}

fn has_text_default(schema: &Schema, kind: Option<Kind>) -> bool {
    let is_plain = matches!(kind, Some(Kind::String | Kind::Integer | Kind::Number));
    is_plain && !schema.contains_key("enum")
}

fn format_hint(kind: Option<Kind>) -> &'static str {
    match kind {
        Some(Kind::Integer) => "int32 or int64",
        Some(Kind::Number) => "float or double",
        _ => "date-time, email, uuid",
    }
}

fn limits(kind: Option<Kind>, entry: Entry, version: OpenApiVersion) -> Vec<FieldInfo> {
    let count = Entry::Count;
    match kind {
        Some(Kind::String) => vec![
            keyword("minLength", "Shortest length", "No limit", count),
            keyword("maxLength", "Longest length", "No limit", count),
            keyword("pattern", "Pattern", "Any text", Entry::Text),
        ],
        Some(Kind::Integer | Kind::Number) => {
            let mut fields = vec![
                keyword("minimum", "Lowest value", "No limit", entry),
                keyword("maximum", "Highest value", "No limit", entry),
            ];
            if version == OpenApiVersion::V3_1 {
                fields.push(keyword("exclusiveMinimum", "Greater than", "No limit", entry));
                fields.push(keyword("exclusiveMaximum", "Less than", "No limit", entry));
            }
            fields.push(keyword("multipleOf", "Multiple of", "Any step", entry));
            fields
        }
        Some(Kind::Array) => vec![
            keyword("minItems", "Fewest items", "No limit", count),
            keyword("maxItems", "Most items", "No limit", count),
        ],
        _ => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlagInfo {
    pub keyword: &'static str,
    pub title: &'static str,
}

const fn flag(keyword: &'static str, title: &'static str) -> FlagInfo {
    FlagInfo { keyword, title }
}

pub fn flags_for(schema: &Schema, version: OpenApiVersion, is_property: bool) -> Vec<FlagInfo> {
    let mut flags = Vec::new();
    if is_property {
        flags.push(flag("readOnly", "Read only"));
        flags.push(flag("writeOnly", "Write only"));
    }
    flags.push(flag("deprecated", "Deprecated"));
    match kind_of(schema) {
        Some(Kind::Array) => flags.push(flag("uniqueItems", "No repeated items")),
        Some(Kind::Integer | Kind::Number) if version == OpenApiVersion::V3_0 => {
            flags.push(flag("exclusiveMinimum", "Exclude the lowest value"));
            flags.push(flag("exclusiveMaximum", "Exclude the highest value"));
        }
        _ => {}
    }
    flags.retain(|flag| schema.get(flag.keyword).is_none_or(Value::is_boolean));
    flags
}

pub fn unhandled_keywords<'a>(
    schema: &'a Schema,
    fields: &[FieldInfo],
    flags: &[FlagInfo],
    version: OpenApiVersion,
) -> Vec<&'a str> {
    let is_field = |name: &str| {
        fields
            .iter()
            .any(|field| matches!(field.target, FieldTarget::Keyword(keyword) if keyword == name))
    };
    let is_link = schema.contains_key("$ref");
    let kind = kind_of(schema);
    let is_handled = |name: &str| match name {
        "$ref" => true,
        _ if is_link => is_field(name),
        "type" | "enum" | "oneOf" | "anyOf" | "allOf" => true,
        "nullable" => version == OpenApiVersion::V3_0,
        "default" => is_field(name) || kind == Some(Kind::Boolean) || schema.contains_key("enum"),
        "properties" | "required" => kind == Some(Kind::Object),
        "items" => kind == Some(Kind::Array),
        _ => is_field(name) || flags.iter().any(|flag| flag.keyword == name),
    };
    let names = schema.keys().map(String::as_str);
    names.filter(|name| !is_handled(name)).collect()
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/details/fields.rs"]
mod tests;
