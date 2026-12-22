use super::{Finding, Fix, suggest::closest};
use crate::{
    Document, Pointer,
    model::{entries, security_requirement_lists},
};

pub(super) fn check(document: &Document) -> Vec<Finding> {
    let root = document.value();
    let known: Vec<_> = entries(root.pointer("/components/securitySchemes"))
        .map(|(name, _)| name.as_str())
        .collect();
    security_requirement_lists(root)
        .into_iter()
        .flat_map(|(at, requirements)| {
            requirements.iter().enumerate().flat_map(move |(index, requirement)| {
                let at = at.child(index);
                entries(Some(requirement)).map(move |(name, _)| (at.child(name), name.as_str()))
            })
        })
        .filter(|(_, name)| !known.contains(name))
        .map(|(at, name)| unknown_scheme(at, name, &known))
        .collect()
}

fn unknown_scheme(at: Pointer, name: &str, known: &[&str]) -> Finding {
    let missing = format!("Can't find security scheme {name}.");
    match closest(name, known.iter().copied()) {
        Some(suggestion) => {
            let fix = Fix::rename("Fix", at.clone(), suggestion);
            Finding::error(at, format!("{missing} Did you mean {suggestion}?")).with_fix(Some(fix))
        }
        None => Finding::error(at, missing),
    }
}
