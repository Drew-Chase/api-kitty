mod arrays;
mod composition;
mod discriminator;
mod numbers;
mod objects;
mod path;
mod session;
mod strings;
mod values;

use serde_json::Value;

use crate::dialect::Dialect;
pub(crate) use session::Direction;
use session::Session;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub instance_path: String,
    pub message: String,
}

pub(crate) struct Outcome {
    pub(crate) violations: Vec<Violation>,
    pub(crate) complete: bool,
    pub(crate) missing_references: Vec<String>,
}

pub fn validate(root: &Value, schema: &Value, instance: &Value, dialect: Dialect) -> Vec<Violation> {
    let mut outcome = run(root, schema, instance, dialect, Direction::Either);
    if !outcome.complete {
        outcome.violations.push(Violation {
            instance_path: String::new(),
            message: "was not checked completely, because the schema is too deep or too complex".to_owned(),
        });
    }
    outcome.violations
}

pub(crate) fn run(root: &Value, schema: &Value, instance: &Value, dialect: Dialect, direction: Direction) -> Outcome {
    let mut session = Session::new(root, dialect, direction, instance);
    session.evaluate(schema, instance);
    session.finish()
}

#[cfg(test)]
#[path = "../tests/validate.rs"]
mod tests;
