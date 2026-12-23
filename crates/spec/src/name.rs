use serde_json::Value;

use crate::{Document, Pointer, SpecError};

pub const NAME_KEY: &str = "x-apikitten-name";

impl Document {
    pub fn name(&self) -> Option<String> {
        let written = self.value().get(NAME_KEY).and_then(Value::as_str)?;
        let name = on_one_line(written);
        (!name.is_empty()).then_some(name)
    }

    pub fn set_name(&mut self, name: &str) -> Result<(), SpecError> {
        let at = Pointer::root().child(NAME_KEY);
        let name = on_one_line(name);
        if !name.is_empty() {
            self.set(&at, name.into())
        } else if self.get(&at).is_some() {
            self.remove(&at)
        } else {
            Ok(())
        }
    }
}

fn on_one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
#[path = "../tests/name.rs"]
mod tests;
