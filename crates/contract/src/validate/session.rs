use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

use regex::Regex;
use serde_json::Value;

use super::path::{self, Segment};
use super::{Outcome, Violation};
use crate::dialect::Dialect;
use crate::json::count_nodes;
use crate::{pattern, refs};

const MAX_VIOLATIONS: usize = 50;
const MAX_DEPTH: usize = 400;
const BASE_BUDGET: usize = 2_000_000;
const BUDGET_PER_INSTANCE_NODE: usize = 64;
const MAX_REFERENCE_HOPS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Either,
    Response,
}

impl Direction {
    pub(super) fn exempting_keywords(self) -> &'static [&'static str] {
        match self {
            Direction::Either => &["readOnly", "writeOnly"],
            Direction::Response => &["writeOnly"],
        }
    }
}

type Visit = (usize, usize);

pub(super) struct Session<'a> {
    pub(super) root: &'a Value,
    pub(super) dialect: Dialect,
    pub(super) direction: Direction,
    found: Vec<Violation>,
    limit: usize,
    path: Vec<Segment>,
    active: Vec<(&'a Value, Visit)>,
    remembered: HashMap<Visit, bool>,
    assumptions: usize,
    budget: usize,
    complete: bool,
    missing_references: BTreeSet<String>,
    patterns: HashMap<String, Option<Rc<Regex>>>,
}

impl<'a> Session<'a> {
    pub(super) fn new(root: &'a Value, dialect: Dialect, direction: Direction, instance: &Value) -> Self {
        let budget = count_nodes(instance)
            .saturating_mul(BUDGET_PER_INSTANCE_NODE)
            .saturating_add(BASE_BUDGET);
        Session {
            root,
            dialect,
            direction,
            found: Vec::new(),
            limit: MAX_VIOLATIONS,
            path: Vec::new(),
            active: Vec::new(),
            remembered: HashMap::new(),
            assumptions: 0,
            budget,
            complete: true,
            missing_references: BTreeSet::new(),
            patterns: HashMap::new(),
        }
    }

    pub(super) fn finish(self) -> Outcome {
        Outcome {
            violations: self.found,
            complete: self.complete,
            missing_references: self.missing_references.into_iter().collect(),
        }
    }

    pub(super) fn evaluate(&mut self, schema: &'a Value, instance: &'a Value) {
        if self.is_full() || !self.spend(1) {
            return;
        }
        let Some(schema) = self.skip_plain_references(schema) else {
            return;
        };
        if schema == &Value::Bool(false) {
            self.report("is not allowed here");
            return;
        }
        if !schema.is_object() {
            return;
        }
        let visit = (
            std::ptr::from_ref(schema) as usize,
            std::ptr::from_ref(instance) as usize,
        );
        if self.active.iter().any(|(_, active)| *active == visit) {
            self.assumptions += 1;
            return;
        }
        match self.remembered.get(&visit) {
            Some(true) => return,
            Some(false) if self.limit == 1 => {
                self.report("does not match");
                return;
            }
            _ => {}
        }
        if self.active.len() >= MAX_DEPTH {
            self.complete = false;
            return;
        }
        let found_before = self.found.len();
        let assumptions_before = self.assumptions;
        self.active.push((schema, visit));
        self.apply(schema, instance);
        self.active.pop();
        if self.complete && self.assumptions == assumptions_before {
            self.remembered.insert(visit, self.found.len() == found_before);
        }
    }

    fn apply(&mut self, schema: &'a Value, instance: &'a Value) {
        if self.accepts_as_nullable(schema, instance) {
            return;
        }
        if let Some(reference) = refs::reference_of(schema)
            && let Some(target) = self.target(reference)
        {
            self.evaluate(target, instance);
        }
        if !self.check_type(schema, instance) {
            return;
        }
        self.check_fixed_values(schema, instance);
        match instance {
            Value::Number(number) => self.check_number(schema, number),
            Value::String(text) => self.check_string(schema, text),
            Value::Array(items) => self.check_array(schema, items),
            Value::Object(map) => self.check_object(schema, map, instance),
            Value::Null | Value::Bool(_) => {}
        }
        self.check_composition(schema, instance);
    }

    fn accepts_as_nullable(&self, schema: &Value, instance: &Value) -> bool {
        self.dialect == Dialect::OpenApi3_0 && instance.is_null() && schema.get("nullable") == Some(&Value::Bool(true))
    }

    fn skip_plain_references(&mut self, schema: &'a Value) -> Option<&'a Value> {
        let mut current = schema;
        for _ in 0..MAX_REFERENCE_HOPS {
            match refs::reference_of(current) {
                Some(reference) if self.is_only_a_reference(current) => {
                    current = self.target(reference)?;
                }
                _ => return Some(current),
            }
        }
        None
    }

    fn is_only_a_reference(&self, schema: &Value) -> bool {
        self.dialect == Dialect::OpenApi3_0 || schema.as_object().is_some_and(|map| map.len() == 1)
    }

    pub(super) fn target(&mut self, reference: &str) -> Option<&'a Value> {
        let target = refs::lookup(self.root, reference);
        if target.is_none() {
            self.missing_references.insert(reference.to_owned());
        }
        target
    }

    pub(super) fn spend(&mut self, amount: usize) -> bool {
        match self.budget.checked_sub(amount) {
            Some(remaining) => self.budget = remaining,
            None => self.complete = false,
        }
        self.complete
    }

    pub(super) fn is_full(&self) -> bool {
        self.found.len() >= self.limit
    }

    pub(super) fn report(&mut self, message: impl Into<String>) {
        if self.complete && !self.is_full() {
            self.found.push(Violation {
                instance_path: path::render(&self.path),
                message: message.into(),
            });
        }
    }

    pub(super) fn report_at(&mut self, key: &str, message: impl Into<String>) {
        self.path.push(Segment::Key(key.to_owned()));
        self.report(message);
        self.path.pop();
    }

    pub(super) fn evaluate_property(&mut self, key: &str, schema: &'a Value, instance: &'a Value) {
        self.path.push(Segment::Key(key.to_owned()));
        self.evaluate(schema, instance);
        self.path.pop();
    }

    pub(super) fn evaluate_item(&mut self, index: usize, schema: &'a Value, instance: &'a Value) {
        self.path.push(Segment::Index(index));
        self.evaluate(schema, instance);
        self.path.pop();
    }

    pub(super) fn violations_of(&mut self, schema: &'a Value, instance: &'a Value) -> Vec<Violation> {
        self.trial(schema, instance, MAX_VIOLATIONS)
    }

    pub(super) fn matches(&mut self, schema: &'a Value, instance: &'a Value) -> bool {
        self.trial(schema, instance, 1).is_empty()
    }

    fn trial(&mut self, schema: &'a Value, instance: &'a Value, limit: usize) -> Vec<Violation> {
        let outer_found = std::mem::take(&mut self.found);
        let outer_limit = std::mem::replace(&mut self.limit, limit);
        self.evaluate(schema, instance);
        self.limit = outer_limit;
        std::mem::replace(&mut self.found, outer_found)
    }

    pub(super) fn adopt(&mut self, violations: Vec<Violation>) {
        let room = self.limit.saturating_sub(self.found.len());
        if self.complete {
            self.found.extend(violations.into_iter().take(room));
        }
    }

    pub(super) fn matches_name(&mut self, schema: &'a Value, name: &str) -> bool {
        let name = Value::String(name.to_owned());
        let mut session = Session::new(self.root, self.dialect, self.direction, &name);
        session.budget = self.budget;
        session.limit = 1;
        session.patterns = std::mem::take(&mut self.patterns);
        session.evaluate(schema, &name);
        self.patterns = std::mem::take(&mut session.patterns);
        self.budget = session.budget;
        self.complete &= session.complete;
        self.missing_references.append(&mut session.missing_references);
        session.found.is_empty()
    }

    pub(super) fn pattern(&mut self, source: &str) -> Option<Rc<Regex>> {
        if let Some(known) = self.patterns.get(source) {
            return known.clone();
        }
        let compiled = pattern::compile(source).map(Rc::new);
        self.patterns.insert(source.to_owned(), compiled.clone());
        compiled
    }

    pub(super) fn schemas_for_current_instance(&self) -> impl Iterator<Item = &'a Value> + '_ {
        let instance = self.active.last().map(|(_, visit)| visit.1);
        self.active
            .iter()
            .filter(move |(_, visit)| Some(visit.1) == instance)
            .map(|(schema, _)| *schema)
    }
}

#[cfg(test)]
#[path = "../../tests/validate/session.rs"]
mod tests;
