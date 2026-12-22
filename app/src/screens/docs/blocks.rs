use kitten_contract::type_label;
use kitten_spec::{MediaType, Method, Operation, Parameter, Response};
use serde_json::Value;

use super::describe::{linked_schemas, paragraphs};
use crate::state::{OperationKey, Outline};

const MOST_ENTRIES: usize = 500;
const LONGEST_NAME: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Block {
    Title {
        method: Method,
        path: String,
        summary: Option<String>,
        deprecated: bool,
    },
    Section(&'static str),
    Paragraph(String),
    Parameter {
        name: String,
        location: &'static str,
        kind: String,
        required: bool,
        schemas: Vec<String>,
    },
    Content {
        media: String,
        kind: String,
        schemas: Vec<String>,
    },
    Response {
        status: String,
    },
}

pub(super) fn of(outline: &Outline, root: &Value, key: &OperationKey) -> Vec<Block> {
    let Some(operation) = outline.operation(key) else {
        return vec![Block::Paragraph("This endpoint is no longer in the spec.".to_owned())];
    };
    let reader = Reader { outline, root };
    let mut blocks = vec![Block::Title {
        method: operation.method,
        path: clip(&operation.path),
        summary: operation.summary.as_deref().map(clip),
        deprecated: operation.deprecated,
    }];
    reader.description(operation.description.as_deref(), &mut blocks);
    reader.parameters(operation, &mut blocks);
    reader.request_body(operation, &mut blocks);
    reader.responses(&operation.responses, &mut blocks);
    blocks
}

struct Reader<'a> {
    outline: &'a Outline,
    root: &'a Value,
}

impl Reader<'_> {
    fn description(&self, description: Option<&str>, blocks: &mut Vec<Block>) {
        let paragraphs = description.map(paragraphs).unwrap_or_default();
        blocks.extend(paragraphs.into_iter().map(Block::Paragraph));
    }

    fn parameters(&self, operation: &Operation, blocks: &mut Vec<Block>) {
        if operation.parameters.is_empty() {
            return;
        }
        blocks.push(Block::Section("Parameters"));
        for parameter in operation.parameters.iter().take(MOST_ENTRIES) {
            self.parameter(parameter, blocks);
        }
    }

    fn parameter(&self, parameter: &Parameter, blocks: &mut Vec<Block>) {
        blocks.push(Block::Parameter {
            name: clip(&parameter.name),
            location: parameter.location.key(),
            kind: type_label(self.root, &parameter.schema),
            required: parameter.required,
            schemas: self.links(Some(&parameter.schema)),
        });
        self.description(parameter.description.as_deref(), blocks);
    }

    fn request_body(&self, operation: &Operation, blocks: &mut Vec<Block>) {
        let Some(body) = &operation.request_body else { return };
        blocks.push(Block::Section("Request body"));
        if body.required {
            blocks.push(Block::Paragraph("A body is required.".to_owned()));
        }
        self.content(&body.content, blocks);
    }

    fn responses(&self, responses: &[Response], blocks: &mut Vec<Block>) {
        if responses.is_empty() {
            return;
        }
        blocks.push(Block::Section("Responses"));
        for response in responses.iter().take(MOST_ENTRIES) {
            blocks.push(Block::Response {
                status: clip(&response.status),
            });
            self.description(Some(&response.description), blocks);
            self.content(&response.content, blocks);
        }
    }

    fn content(&self, content: &[MediaType], blocks: &mut Vec<Block>) {
        blocks.extend(content.iter().take(MOST_ENTRIES).map(|media| {
            Block::Content {
                media: clip(&media.name),
                kind: media
                    .schema
                    .as_ref()
                    .map_or_else(String::new, |schema| type_label(self.root, schema)),
                schemas: self.links(media.schema.as_ref()),
            }
        }));
    }

    fn links(&self, schema: Option<&Value>) -> Vec<String> {
        let mut names = schema.map(linked_schemas).unwrap_or_default();
        names.retain(|name| self.outline.schema(name).is_some());
        names
    }
}

fn clip(text: &str) -> String {
    match text.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_owned(),
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/docs/blocks.rs"]
mod tests;
