use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use crate::{Document, Pointer, model::security_requirement_lists, pointer::step};

const MAX_HOPS: usize = 64;
const NAME_MAPS: [&str; 19] = [
    "$defs",
    "callbacks",
    "content",
    "definitions",
    "dependentSchemas",
    "encoding",
    "headers",
    "links",
    "parameters",
    "pathItems",
    "paths",
    "patternProperties",
    "properties",
    "requestBodies",
    "responses",
    "schemas",
    "securitySchemes",
    "variables",
    "webhooks",
];
const PLAIN_DATA: [&str; 5] = ["const", "default", "enum", "example", "security"];

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Reference {
    pub holder: Pointer,
    pub written_at: Pointer,
    pub written: String,
    pub kind: ReferenceKind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ReferenceKind {
    Ref,
    DiscriminatorMapping,
}

impl Reference {
    pub fn target(&self) -> Option<Pointer> {
        let by_name = || is_schema_name(&self.written).then(|| schema_pointer(&self.written));
        match self.kind {
            ReferenceKind::Ref => Pointer::from_fragment(&self.written),
            ReferenceKind::DiscriminatorMapping => Pointer::from_fragment(&self.written).or_else(by_name),
        }
    }

    pub fn is_external(&self) -> bool {
        let is_name = self.kind == ReferenceKind::DiscriminatorMapping && is_schema_name(&self.written);
        !self.written.starts_with('#') && !is_name
    }

    pub fn with_target(&self, target: &Pointer) -> String {
        match target.last() {
            Some(name) if !self.written.starts_with('#') => name.to_owned(),
            _ => target.to_fragment(),
        }
    }
}

pub(crate) fn schema_pointer(name: &str) -> Pointer {
    Pointer::root().child("components").child("schemas").child(name)
}

pub(crate) fn is_schema_name(name: &str) -> bool {
    let is_allowed = |character: char| character.is_ascii_alphanumeric() || "._-".contains(character);
    !name.is_empty() && name.chars().all(is_allowed) && !name.ends_with(".json") && !name.ends_with(".yaml")
}

type Place<'a> = (Pointer, &'a Value);

pub(crate) fn resolve<'a>(root: &'a Value, at: &Pointer) -> Option<Place<'a>> {
    let mut hops = 0;
    let place = walk(root, at, &mut hops)?;
    dereference(root, place, &mut hops)
}

pub(crate) fn exists(root: &Value, at: &Pointer) -> bool {
    walk(root, at, &mut 0).is_some()
}

fn walk<'a>(root: &'a Value, at: &Pointer, hops: &mut usize) -> Option<Place<'a>> {
    let mut place = (Pointer::root(), root);
    for segment in at.segments() {
        if step(place.1, segment).is_none() {
            place = dereference(root, place, hops)?;
        }
        place = (place.0.child(segment), step(place.1, segment)?);
    }
    Some(place)
}

fn dereference<'a>(root: &'a Value, mut place: Place<'a>, hops: &mut usize) -> Option<Place<'a>> {
    while let Some(reference) = place.1.get("$ref").and_then(Value::as_str) {
        *hops += 1;
        if *hops > MAX_HOPS {
            return None;
        }
        place = walk(root, &Pointer::from_fragment(reference)?, hops)?;
    }
    Some(place)
}

pub(crate) fn collect(root: &Value) -> Vec<Reference> {
    let mut references = Vec::new();
    visit(root, &Pointer::root(), Role::Object, &mut references);
    references
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Object,
    NameMap,
    ExampleMap,
    Example,
}

fn visit(value: &Value, at: &Pointer, role: Role, found: &mut Vec<Reference>) {
    match value {
        Value::Array(items) if role != Role::ExampleMap => {
            for (index, item) in items.iter().enumerate() {
                visit(item, &at.child(index), Role::Object, found);
            }
        }
        Value::Object(entries) => visit_object(entries, at, role, found),
        _ => {}
    }
}

fn visit_object(entries: &Map<String, Value>, at: &Pointer, role: Role, found: &mut Vec<Reference>) {
    if role == Role::Object || role == Role::Example {
        let reference = entries.get("$ref").and_then(Value::as_str);
        found.extend(reference.map(|written| Reference {
            holder: at.clone(),
            written_at: at.child("$ref"),
            written: written.to_owned(),
            kind: ReferenceKind::Ref,
        }));
    }
    match role {
        Role::Example => {}
        Role::NameMap => visit_all(entries, at, Role::Object, found),
        Role::ExampleMap => visit_all(entries, at, Role::Example, found),
        Role::Object => {
            for (key, value) in entries {
                visit_field(key, value, &at.child(key), found);
            }
        }
    }
}

fn visit_all(entries: &Map<String, Value>, at: &Pointer, role: Role, found: &mut Vec<Reference>) {
    for (key, value) in entries {
        visit(value, &at.child(key), role, found);
    }
}

fn visit_field(key: &str, value: &Value, at: &Pointer, found: &mut Vec<Reference>) {
    match key {
        "discriminator" => visit_discriminator(value, at, found),
        "examples" => visit(value, at, Role::ExampleMap, found),
        _ if key.starts_with("x-") || PLAIN_DATA.contains(&key) => {}
        _ if NAME_MAPS.contains(&key) => visit(value, at, Role::NameMap, found),
        _ => visit(value, at, Role::Object, found),
    }
}

fn visit_discriminator(value: &Value, at: &Pointer, found: &mut Vec<Reference>) {
    let mapping = value.get("mapping").and_then(Value::as_object);
    let targets = mapping.into_iter().flatten();
    found.extend(targets.filter_map(|(key, target)| {
        Some(Reference {
            holder: at.clone(),
            written_at: at.child("mapping").child(key),
            written: target.as_str()?.to_owned(),
            kind: ReferenceKind::DiscriminatorMapping,
        })
    }));
}

impl Document {
    pub fn usages_of(&self, at: &Pointer) -> Vec<Pointer> {
        if let [components, group, name] = at.segments()
            && components == "components"
            && group == "securitySchemes"
        {
            return self.security_usages(name);
        }
        let points_here = |reference: &Reference| reference.target().is_some_and(|target| target.starts_with(at));
        let references = collect(self.value());
        references
            .into_iter()
            .filter(points_here)
            .map(|reference| reference.holder)
            .collect()
    }

    pub fn schema_uses(&self) -> HashMap<String, usize> {
        let mut uses = HashMap::new();
        for reference in collect(self.value()) {
            let target = reference.target();
            let Some([components, group, name, ..]) = target.as_ref().map(Pointer::segments) else {
                continue;
            };
            let is_schema = components == "components" && group == "schemas";
            if is_schema && !reference.holder.starts_with(&schema_pointer(name)) {
                *uses.entry(name.clone()).or_insert(0) += 1;
            }
        }
        uses
    }

    fn security_usages(&self, name: &str) -> Vec<Pointer> {
        let requirements = security_requirement_lists(self.value());
        requirements
            .into_iter()
            .flat_map(|(at, requirements)| {
                requirements
                    .iter()
                    .enumerate()
                    .filter(|(_, requirement)| requirement.get(name).is_some())
                    .map(|(index, _)| at.child(index))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

pub(crate) fn ends_in_a_loop(root: &Value, start: &Pointer) -> bool {
    let mut seen = HashSet::new();
    let mut at = start.clone();
    while seen.insert(at.clone()) {
        let reference = at.lookup(root).and_then(|value| value.get("$ref"));
        match reference.and_then(Value::as_str).and_then(Pointer::from_fragment) {
            Some(next) => at = next,
            None => return false,
        }
    }
    true
}

#[cfg(test)]
#[path = "../tests/references.rs"]
mod tests;
