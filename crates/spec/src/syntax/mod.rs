mod evaluate;
mod json;
mod lines;
mod node;
mod offsets;
pub(crate) mod scalar;
pub(crate) mod text;
mod yaml;

use std::{collections::HashSet, fmt};

use serde_json::Value;

pub(crate) use lines::LineIndex;
pub(crate) use node::{Child, Collection, Key, Kind, Layout, Node, Scalar, ScalarStyle, Shape};

pub(crate) const MAX_DEPTH: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Format {
    Yaml,
    Json,
}

impl Format {
    pub(crate) fn extensions(self) -> &'static str {
        match self {
            Self::Yaml => ".yaml or .yml",
            Self::Json => ".json",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Yaml => "YAML",
            Self::Json => "JSON",
        })
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Parsed {
    pub root: Node,
    pub value: Value,
    pub aliased_anchors: HashSet<usize>,
}

impl Parsed {
    pub fn empty() -> Self {
        Self {
            root: Node::absent(0),
            value: Value::Null,
            aliased_anchors: HashSet::new(),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct SyntaxError {
    pub offset: usize,
    pub message: String,
}

impl SyntaxError {
    fn new(offset: usize, message: impl Into<String>) -> Self {
        Self {
            offset,
            message: message.into(),
        }
    }

    fn too_deep(offset: usize) -> Self {
        Self::new(offset, format!("Values are nested more than {MAX_DEPTH} levels deep."))
    }
}

pub(crate) fn parse(text: &str, format: Format) -> Result<Parsed, SyntaxError> {
    let root = match format {
        Format::Yaml => yaml::parse(text)?,
        Format::Json => json::parse(text)?,
    };
    let (value, aliased_anchors) = evaluate::evaluate(&root)?;
    Ok(Parsed {
        root,
        value,
        aliased_anchors,
    })
}

#[cfg(test)]
#[path = "../../tests/syntax/mod.rs"]
mod tests;
