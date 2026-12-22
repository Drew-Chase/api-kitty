use kitten_contract::{example, validate};
use kitten_spec::{MediaType, OpenApiVersion, Operation};
use kitten_ui::code_editor::CodeLanguage;
use kitten_ui::text_view::TextDocument;
use serde_json::Value;

use super::edit::version_of;
use super::model::clip;
use super::model::link::linked_schema;
use crate::request::dialect;
use crate::state::{OperationKey, Snapshot};

const MOST_CHOICES: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Operation {
        key: OperationKey,
        name: String,
        is_name_unique: bool,
    },
    Schema(usize),
    Generated,
}

impl Source {
    pub fn label(&self) -> String {
        match self {
            Self::Operation {
                name,
                is_name_unique: true,
                ..
            } => clip(name),
            Self::Operation { key, name, .. } => clip(&format!("{name}, {key}")),
            Self::Schema(0) => "Schema example".to_owned(),
            Self::Schema(index) => format!("Schema example {}", index + 1),
            Self::Generated => "Generated example".to_owned(),
        }
    }
}

pub struct Prepared {
    pub choices: Vec<Source>,
    pub source: Source,
    pub problem: Option<String>,
}

pub struct ExampleSet {
    pub prepared: Prepared,
    pub text: TextDocument,
}

pub fn prepare(snapshot: &Snapshot, name: &str, wanted: Option<&Source>) -> Option<ExampleSet> {
    let schema = &snapshot.outline.schema(name)?.schema;
    let spec = &snapshot.document;
    let root = spec.value();
    let mut found = written_examples(&snapshot.outline.operations, name);
    found.extend(schema_examples(schema, version_of(spec)));
    found.truncate(MOST_CHOICES);
    found.push((Source::Generated, None));
    let position = wanted.and_then(|wanted| found.iter().position(|(source, _)| source == wanted));
    let (source, written) = found.get(position.unwrap_or(0))?.clone();
    let value = match written {
        Some(value) => value.clone(),
        None => example(root, schema, dialect(spec)),
    };
    let problem = describe_problems(root, schema, &value, spec);
    let text = serde_json::to_string_pretty(&value).unwrap_or_default();
    Some(ExampleSet {
        prepared: Prepared {
            choices: found.into_iter().map(|(source, _)| source).collect(),
            source,
            problem,
        },
        text: TextDocument::new(text, CodeLanguage::Json),
    })
}

fn describe_problems(root: &Value, schema: &Value, value: &Value, spec: &kitten_spec::Document) -> Option<String> {
    let violations = validate(root, schema, value, dialect(spec));
    let first = violations.first()?;
    let place = match first.instance_path.as_str() {
        "" => "The example".to_owned(),
        path => format!("\"{}\"", clip(path)),
    };
    let others = match violations.len() - 1 {
        0 => String::new(),
        1 => " (and 1 more problem)".to_owned(),
        count => format!(" (and {count} more problems)"),
    };
    Some(format!("{place} {}{others}", clip(&first.message)))
}

type Found<'a> = Vec<(Source, Option<&'a Value>)>;

fn written_examples<'a>(operations: &'a [Operation], schema: &str) -> Found<'a> {
    let mut found: Vec<(OperationKey, &str, &Value)> = Vec::new();
    for operation in operations {
        let responses = operation.responses.iter().flat_map(|response| &response.content);
        let bodies = operation.request_body.iter().flat_map(|body| &body.content);
        let using = responses.chain(bodies).filter(|media| uses(media, schema));
        for (name, value) in using.flat_map(|media| &media.examples) {
            found.push((OperationKey::of(operation), name, value));
        }
        if found.len() >= MOST_CHOICES {
            break;
        }
    }
    found.truncate(MOST_CHOICES);
    let count = |wanted: &str| found.iter().filter(|(_, name, _)| *name == wanted).count();
    let sources = found.iter().map(|(key, name, value)| {
        let source = Source::Operation {
            key: key.clone(),
            name: (*name).to_owned(),
            is_name_unique: count(name) == 1,
        };
        (source, Some(*value))
    });
    sources.collect()
}

fn uses(media: &MediaType, schema: &str) -> bool {
    let reference = media.schema.as_ref().and_then(|written| written.get("$ref")?.as_str());
    reference.and_then(linked_schema).as_deref() == Some(schema)
}

fn schema_examples(schema: &Value, version: OpenApiVersion) -> Found<'_> {
    let several = schema.get("examples").and_then(Value::as_array);
    let several = several
        .filter(|_| version == OpenApiVersion::V3_1)
        .into_iter()
        .flatten();
    let written = schema.get("example").into_iter().chain(several);
    let numbered = written.enumerate();
    numbered
        .map(|(index, value)| (Source::Schema(index), Some(value)))
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/screens/schema_editor/examples.rs"]
mod tests;
