use serde_json::Value;

use super::{
    quoting,
    style::{Notation, Spacing, Style},
};
use crate::syntax::ScalarStyle;

pub(super) struct Rendered {
    pub head: String,
    pub body: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Position {
    AfterKey,
    AfterDash,
}

pub(super) fn block_value(
    value: &Value,
    style: &Style,
    owner_column: usize,
    position: Position,
    old: Option<ScalarStyle>,
) -> Rendered {
    let column = match (position, value) {
        (Position::AfterDash, _) => owner_column + 2,
        (Position::AfterKey, Value::Array(_)) => owner_column + style.sequence_offset,
        (Position::AfterKey, _) => owner_column + style.step,
    };
    if let Some(literal) = literal_block(value, style, column) {
        return literal;
    }
    if !is_populated(value) {
        return Rendered {
            head: inline(value, style, old, false),
            body: Vec::new(),
        };
    }
    let mut body = collection_lines(value, style, column);
    let head = match position {
        Position::AfterKey => String::new(),
        Position::AfterDash => body.remove(0).trim_start().to_owned(),
    };
    Rendered { head, body }
}

pub(super) fn collection_lines(value: &Value, style: &Style, column: usize) -> Vec<String> {
    match value {
        Value::Object(entries) => entries
            .iter()
            .flat_map(|(key, value)| entry_lines(key, value, style, column))
            .collect(),
        Value::Array(items) => items.iter().flat_map(|item| item_lines(item, style, column)).collect(),
        scalar => vec![inline(scalar, style, None, false)],
    }
}

pub(super) fn entry_lines(key: &str, value: &Value, style: &Style, column: usize) -> Vec<String> {
    let key = quoting::key(key, style, None, false);
    let rendered = block_value(value, style, column, Position::AfterKey, None);
    introduced_lines(format!("{key}:"), rendered, column)
}

pub(super) fn item_lines(value: &Value, style: &Style, column: usize) -> Vec<String> {
    let rendered = block_value(value, style, column, Position::AfterDash, None);
    introduced_lines("-".to_owned(), rendered, column)
}

fn introduced_lines(introduction: String, rendered: Rendered, column: usize) -> Vec<String> {
    let mut line = " ".repeat(column) + &introduction;
    if !rendered.head.is_empty() {
        line.push(' ');
        line.push_str(&rendered.head);
    }
    std::iter::once(line).chain(rendered.body).collect()
}

fn literal_block(value: &Value, style: &Style, column: usize) -> Option<Rendered> {
    let text = value.as_str().filter(|_| !style.is_cautious)?;
    let header = quoting::literal_header(text)?;
    let lines = text.strip_suffix('\n').unwrap_or(text).split('\n');
    let indent = " ".repeat(column);
    let indented = lines.map(|line| {
        if line.is_empty() {
            String::new()
        } else {
            format!("{indent}{line}")
        }
    });
    Some(Rendered {
        head: header.to_owned(),
        body: indented.collect(),
    })
}

pub(super) fn is_populated(value: &Value) -> bool {
    match value {
        Value::Object(entries) => !entries.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => false,
    }
}

pub(super) fn inline(value: &Value, style: &Style, old: Option<ScalarStyle>, in_flow: bool) -> String {
    let (separator, colon) = match style.notation {
        Notation::Json {
            spacing: Spacing::Minified,
            ..
        } => (",", ":"),
        _ => (", ", ": "),
    };
    match value {
        Value::String(text) => quoting::string(text, style, old, in_flow),
        Value::Array(items) => {
            let items: Vec<_> = items.iter().map(|item| inline(item, style, None, true)).collect();
            format!("[{}]", items.join(separator))
        }
        Value::Object(entries) => {
            let entries = entries.iter().map(|(key, value)| {
                let key = quoting::key(key, style, None, true);
                format!("{key}{colon}{}", inline(value, style, None, true))
            });
            format!("{{{}}}", entries.collect::<Vec<_>>().join(separator))
        }
        other => other.to_string(),
    }
}

pub(super) fn flow_value(value: &Value, style: &Style, line_indent: &str) -> String {
    match &style.notation {
        Notation::Json {
            indent,
            spacing: Spacing::Lines,
        } if is_populated(value) => json_lines(value, style, indent, line_indent),
        _ => inline(value, style, None, true),
    }
}

fn json_lines(value: &Value, style: &Style, indent: &str, line_indent: &str) -> String {
    let inner_indent = format!("{line_indent}{indent}");
    let (open, close, children): (_, _, Vec<_>) = match value {
        Value::Object(entries) => {
            let children = entries.iter().map(|(key, value)| {
                let value = flow_value(value, style, &inner_indent);
                format!("{}: {value}", quoting::double_quoted(key))
            });
            ('{', '}', children.collect())
        }
        Value::Array(items) => {
            let children = items.iter().map(|item| flow_value(item, style, &inner_indent));
            ('[', ']', children.collect())
        }
        scalar => return inline(scalar, style, None, true),
    };
    let newline = style.newline;
    let separator = format!(",{newline}{inner_indent}");
    format!(
        "{open}{newline}{inner_indent}{}{newline}{line_indent}{close}",
        children.join(&separator)
    )
}
