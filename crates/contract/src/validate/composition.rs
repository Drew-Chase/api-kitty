use serde_json::Value;

use super::session::Session;
use crate::json::{Kind, declared_types};
use crate::type_label::type_label;

const MAX_NAMED_ALTERNATIVES: usize = 6;

#[derive(Clone, Copy)]
enum Choice {
    AtLeastOne,
    ExactlyOne,
}

impl<'a> Session<'a> {
    pub(super) fn check_composition(&mut self, schema: &'a Value, instance: &'a Value) {
        if let Some(Value::Array(members)) = schema.get("allOf") {
            for member in members {
                self.evaluate(member, instance);
            }
        }
        if !self.follow_discriminator(schema, instance) {
            if let Some(Value::Array(members)) = schema.get("anyOf") {
                self.check_choice(members, instance, Choice::AtLeastOne);
            }
            if let Some(Value::Array(members)) = schema.get("oneOf") {
                self.check_choice(members, instance, Choice::ExactlyOne);
            }
        }
        self.check_not(schema, instance);
        self.check_condition(schema, instance);
    }

    fn check_choice(&mut self, members: &'a [Value], instance: &'a Value, choice: Choice) {
        let mut matching = Vec::new();
        for member in members {
            if !self.spend(1) {
                return;
            }
            if self.matches(member, instance) {
                matching.push(member);
                if matches!(choice, Choice::AtLeastOne) || matching.len() > 1 {
                    break;
                }
            }
        }
        match (matching.len(), choice) {
            (0, _) => self.explain_no_match(members, instance),
            (2.., Choice::ExactlyOne) => {
                let names = self.names(&matching);
                self.report(format!("should match exactly one schema, but matches both {names}"));
            }
            _ => {}
        }
    }

    fn explain_no_match(&mut self, members: &'a [Value], instance: &'a Value) {
        let kind = Kind::of(instance);
        let mut plausible = members.iter().filter(|member| self.may_accept(member, kind));
        match (plausible.next(), plausible.next()) {
            (Some(only), None) => {
                let violations = self.violations_of(only, instance);
                self.adopt(violations);
            }
            _ => {
                let members: Vec<&Value> = members.iter().collect();
                let names = self.names(&members);
                self.report(format!("does not match any of: {names}"));
            }
        }
    }

    fn may_accept(&self, member: &Value, kind: Kind) -> bool {
        let Some(member) = crate::refs::follow(self.root, member) else {
            return true;
        };
        let types = declared_types(member);
        types.is_empty() || types.iter().any(|name| kind.satisfies(name))
    }

    fn names(&self, members: &[&Value]) -> String {
        let mut names: Vec<String> = members
            .iter()
            .take(MAX_NAMED_ALTERNATIVES)
            .map(|member| type_label(self.root, member))
            .collect();
        if members.len() > MAX_NAMED_ALTERNATIVES {
            names.push("...".to_owned());
        }
        names.join(", ")
    }

    fn check_not(&mut self, schema: &'a Value, instance: &'a Value) {
        if let Some(forbidden) = schema.get("not")
            && self.matches(forbidden, instance)
        {
            let name = type_label(self.root, forbidden);
            self.report(format!("matches a schema it is not allowed to match ({name})"));
        }
    }

    fn check_condition(&mut self, schema: &'a Value, instance: &'a Value) {
        let Some(condition) = schema.get("if") else {
            return;
        };
        let branch = if self.matches(condition, instance) {
            schema.get("then")
        } else {
            schema.get("else")
        };
        if let Some(branch) = branch {
            self.evaluate(branch, instance);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/validate/composition.rs"]
mod tests;
