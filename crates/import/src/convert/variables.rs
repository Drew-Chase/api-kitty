use std::{cell::Cell, collections::HashSet};

use crate::collection::Variable;

const MAX_DEPTH: usize = 8;
const MAX_STEPS: usize = 2_000;
const MAX_LENGTH: usize = 1024 * 1024;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Piece<'a> {
    Text(&'a str),
    Variable(&'a str),
}

pub(crate) fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut found = Vec::new();
    let mut plain_from = 0;
    let mut at = 0;
    while let Some(open) = text[at..].find("{{").map(|offset| at + offset) {
        let Some((name, end)) = variable_at(text, open) else {
            at = open + 1;
            continue;
        };
        if plain_from < open {
            found.push(Piece::Text(&text[plain_from..open]));
        }
        found.push(Piece::Variable(name));
        plain_from = end;
        at = end;
    }
    if plain_from < text.len() {
        found.push(Piece::Text(&text[plain_from..]));
    }
    found
}

pub(crate) fn variable_at(text: &str, open: usize) -> Option<(&str, usize)> {
    const MAX_NAME: usize = 200;
    let inside = text[open..].strip_prefix("{{")?;
    let length = inside
        .char_indices()
        .take(MAX_NAME)
        .find(|(_, character)| matches!(character, '{' | '}' | '\n' | '"'))
        .map(|(index, _)| index)?;
    let name = inside[..length].trim();
    let closed = inside[length..].starts_with("}}");
    (closed && !name.is_empty()).then_some((name, open + 2 + length + 2))
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Lookup {
    Known(String),
    Secret,
    Missing,
}

#[derive(Clone)]
pub(crate) struct Scope<'a> {
    layers: Vec<&'a [Variable]>,
    secret_names: &'a HashSet<String>,
}

impl<'a> Scope<'a> {
    pub fn new(secret_names: &'a HashSet<String>) -> Self {
        Self {
            layers: Vec::new(),
            secret_names,
        }
    }

    pub fn with(&self, layer: &'a [Variable]) -> Self {
        let mut scope = self.clone();
        if !layer.is_empty() {
            scope.layers.push(layer);
        }
        scope
    }

    pub fn find(&self, name: &str) -> Lookup {
        self.find_within(name, 0, &Cell::new(MAX_STEPS))
    }

    pub fn resolve(&self, text: &str) -> Lookup {
        self.resolve_within(text, 0, &Cell::new(MAX_STEPS))
    }

    pub fn disabled_values(&self, name: &str) -> Vec<String> {
        self.layers
            .iter()
            .flat_map(|layer| layer.iter())
            .filter(|variable| !variable.enabled && variable.name == name && !variable.value.is_empty())
            .map(|variable| variable.value.clone())
            .collect()
    }

    fn find_within(&self, name: &str, depth: usize, steps: &Cell<usize>) -> Lookup {
        if self.secret_names.contains(name) {
            return Lookup::Secret;
        }
        if depth >= MAX_DEPTH || steps.get() == 0 {
            return Lookup::Missing;
        }
        steps.set(steps.get() - 1);
        let mut variables = self.layers.iter().rev().flat_map(|layer| layer.iter().rev());
        let found = variables.find(|variable| variable.enabled && variable.name == name);
        match found {
            Some(variable) if !variable.value.is_empty() => self.resolve_within(&variable.value, depth + 1, steps),
            _ => Lookup::Missing,
        }
    }

    fn resolve_within(&self, text: &str, depth: usize, steps: &Cell<usize>) -> Lookup {
        let mut resolved = String::new();
        for piece in pieces(text) {
            match piece {
                Piece::Text(plain) => resolved.push_str(plain),
                Piece::Variable(name) => match self.find_within(name, depth, steps) {
                    Lookup::Known(value) => resolved.push_str(&value),
                    other => return other,
                },
            }
            if resolved.len() > MAX_LENGTH {
                return Lookup::Missing;
            }
        }
        Lookup::Known(resolved)
    }
}

#[cfg(test)]
#[path = "../../tests/convert/variables.rs"]
mod tests;
