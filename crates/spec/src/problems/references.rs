use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::{Finding, Fix, suggest::Suggestions};
use crate::{
    Document, Pointer,
    model::entries,
    references::{self, Reference, ends_in_a_loop, schema_pointer},
};

pub(super) fn check(document: &Document) -> Vec<Finding> {
    let root = document.value();
    let references = references::collect(root);
    let mut names = SiblingNames::new();
    let broken = references
        .iter()
        .filter_map(|reference| check_reference(root, reference, &mut names));
    broken.chain(unused_schemas(root, &references)).collect()
}

type SiblingNames<'a> = HashMap<Pointer, Suggestions<'a>>;

fn check_reference<'a>(root: &'a Value, reference: &Reference, names: &mut SiblingNames<'a>) -> Option<Finding> {
    let at = reference.written_at.clone();
    let written = &reference.written;
    if reference.is_external() {
        let message = format!("{written} is in another file, which API Kitten doesn't open.");
        return Some(Finding::warning(at, message));
    }
    let Some(target) = reference.target() else {
        return Some(Finding::warning(
            at,
            format!("API Kitten can't follow the reference {written}."),
        ));
    };
    if ends_in_a_loop(root, &target) {
        return Some(Finding::error(
            at,
            format!("The reference {written} leads back to itself."),
        ));
    }
    if references::exists(root, &target) {
        return None;
    }
    Some(broken_reference(root, reference, &target, names))
}

fn broken_reference<'a>(
    root: &'a Value,
    reference: &Reference,
    target: &Pointer,
    names: &mut SiblingNames<'a>,
) -> Finding {
    let at = reference.written_at.clone();
    let name = target.last().unwrap_or_default();
    let parent = target.parent().unwrap_or_default();
    let missing = match component_kind(target) {
        Some(kind) => format!("Can't find {kind} {name}."),
        None => format!("Can't find {}.", reference.written),
    };
    let siblings = names
        .entry(parent.clone())
        .or_insert_with(|| Suggestions::new(entries(parent.lookup(root)).map(|(key, _)| key.as_str())));
    let Some(suggestion) = siblings.closest(name) else {
        return Finding::error(at, missing);
    };
    let corrected = reference.with_target(&parent.child(suggestion));
    let fix = Fix::replace("Fix", at.clone(), &Value::from(reference.written.as_str()), corrected);
    Finding::error(at, format!("{missing} Did you mean {suggestion}?")).with_fix(Some(fix))
}

fn component_kind(target: &Pointer) -> Option<&'static str> {
    let [components, kind, _] = target.segments() else {
        return None;
    };
    if components != "components" {
        return None;
    }
    Some(match kind.as_str() {
        "schemas" => "schema",
        "responses" => "response",
        "parameters" => "parameter",
        "examples" => "example",
        "requestBodies" => "request body",
        "headers" => "header",
        "securitySchemes" => "security scheme",
        "links" => "link",
        "callbacks" => "callback",
        "pathItems" => "path item",
        _ => return None,
    })
}

fn unused_schemas(root: &Value, references: &[Reference]) -> Vec<Finding> {
    let schemas = schema_pointer("").parent().unwrap_or_default();
    let used: HashSet<_> = references
        .iter()
        .filter_map(|reference| {
            let target = reference.target()?;
            let name = target.segments().get(schemas.segments().len())?.clone();
            let schema = schemas.child(&name);
            let is_from_outside = target.starts_with(&schema) && !reference.holder.starts_with(&schema);
            is_from_outside.then_some(name)
        })
        .collect();
    entries(schemas.lookup(root))
        .filter(|(name, _)| !used.contains(*name))
        .map(|(name, _)| Finding::warning(schemas.child(name), format!("Nothing uses the schema {name}.")))
        .collect()
}
