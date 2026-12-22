use serde_json::Value;

use super::entries;
use crate::{Document, Pointer, references::schema_pointer};

#[derive(Clone, Debug, PartialEq)]
pub struct NamedSchema {
    pub pointer: Pointer,
    pub name: String,
    pub schema: Value,
}

impl Document {
    pub fn schemas(&self) -> Vec<NamedSchema> {
        let schemas = self.value().pointer("/components/schemas");
        entries(schemas)
            .map(|(name, schema)| NamedSchema {
                pointer: schema_pointer(name),
                name: name.clone(),
                schema: schema.clone(),
            })
            .collect()
    }
}
