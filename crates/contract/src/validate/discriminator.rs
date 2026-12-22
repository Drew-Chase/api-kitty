use serde_json::Value;

use super::session::Session;
use crate::refs;

impl<'a> Session<'a> {
    pub(super) fn follow_discriminator(&mut self, schema: &'a Value, instance: &'a Value) -> bool {
        let Some(target) = self.discriminated_schema(schema, instance) else {
            return false;
        };
        let alternatives = ["oneOf", "anyOf"]
            .into_iter()
            .filter_map(|keyword| schema.get(keyword).and_then(Value::as_array))
            .flatten();
        let mut has_alternatives = false;
        let mut is_listed = false;
        for alternative in alternatives {
            has_alternatives = true;
            is_listed |= refs::follow(self.root, alternative).is_some_and(|resolved| std::ptr::eq(resolved, target));
        }
        if has_alternatives && !is_listed {
            return false;
        }
        self.evaluate(target, instance);
        has_alternatives
    }

    fn discriminated_schema(&mut self, schema: &Value, instance: &Value) -> Option<&'a Value> {
        let discriminator = schema.get("discriminator")?;
        let property = discriminator.get("propertyName")?.as_str()?;
        let value = instance.get(property)?.as_str()?;
        let mapped = discriminator
            .get("mapping")
            .and_then(|mapping| mapping.get(value))
            .and_then(Value::as_str)
            .unwrap_or(value);
        let target = match mapped.starts_with('#') {
            true => self.target(mapped),
            false => refs::component_schema(self.root, mapped),
        }?;
        refs::follow(self.root, target)
    }
}

#[cfg(test)]
#[path = "../../tests/validate/discriminator.rs"]
mod tests;
