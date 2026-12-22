mod operations;
mod references;
mod security;
mod structure;
mod suggest;

use serde_json::Value;

use crate::{Document, Pointer, SpecError, edit::Change, edit::changes_to_set};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub severity: Severity,
    pub message: String,
    pub pointer: Pointer,
    pub line: usize,
    pub fix: Option<Fix>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub label: String,
    action: FixAction,
}

#[derive(Clone, Debug, PartialEq)]
enum FixAction {
    Set {
        at: Pointer,
        expected: Option<Value>,
        value: Value,
    },
    Rename {
        at: Pointer,
        key: String,
    },
}

impl Fix {
    fn replace(label: impl Into<String>, at: Pointer, expected: &Value, value: impl Into<Value>) -> Self {
        Self {
            label: label.into(),
            action: FixAction::Set {
                at,
                expected: Some(expected.clone()),
                value: value.into(),
            },
        }
    }

    fn add(label: impl Into<String>, at: Pointer, value: Value) -> Self {
        Self {
            label: label.into(),
            action: FixAction::Set {
                at,
                expected: None,
                value,
            },
        }
    }

    fn rename(label: impl Into<String>, at: Pointer, key: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            action: FixAction::Rename { at, key: key.into() },
        }
    }

    pub(crate) fn changes(&self, root: &Value) -> Result<Vec<Change>, SpecError> {
        match &self.action {
            FixAction::Set { at, expected, value } => {
                let owner_exists = expected.is_some() || self.owner_exists(root, at);
                if at.lookup(root) != expected.as_ref() || !owner_exists {
                    return Err(SpecError::FixOutOfDate);
                }
                changes_to_set(root, at, value.clone())
            }
            FixAction::Rename { at, key } => {
                at.lookup(root).ok_or(SpecError::FixOutOfDate)?;
                Ok(vec![Change::Rename {
                    at: at.clone(),
                    key: key.clone(),
                }])
            }
        }
    }

    fn owner_exists(&self, root: &Value, at: &Pointer) -> bool {
        let owner = at.parent().and_then(|list| list.parent()).unwrap_or_default();
        owner.lookup(root).is_some()
    }
}

struct Finding {
    severity: Severity,
    message: String,
    pointer: Pointer,
    fix: Option<Fix>,
}

impl Finding {
    fn error(pointer: Pointer, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            message: message.into(),
            pointer,
            fix: None,
        }
    }

    fn warning(pointer: Pointer, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(pointer, message)
        }
    }

    fn with_fix(self, fix: Option<Fix>) -> Self {
        Self { fix, ..self }
    }
}

impl Document {
    pub fn problems(&self) -> Vec<Problem> {
        if let Some(problem) = self.syntax_error() {
            return vec![problem.clone()];
        }
        let findings = [
            structure::check(self),
            operations::check(self),
            references::check(self),
            security::check(self),
        ];
        let mut problems: Vec<_> = findings
            .into_iter()
            .flatten()
            .map(|finding| self.locate_problem(finding))
            .collect();
        problems.sort_by_key(|problem| problem.line);
        problems
    }

    fn locate_problem(&self, finding: Finding) -> Problem {
        Problem {
            line: self.nearest_line(&finding.pointer),
            severity: finding.severity,
            message: finding.message,
            pointer: finding.pointer,
            fix: finding.fix,
        }
    }

    fn nearest_line(&self, at: &Pointer) -> usize {
        let ancestors = std::iter::successors(Some(at.clone()), Pointer::parent);
        ancestors.into_iter().find_map(|at| self.line_of(&at)).unwrap_or(1)
    }
}

#[cfg(test)]
#[path = "../../tests/problems/mod.rs"]
mod tests;
