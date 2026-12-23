use super::{Finding, Fix, suggest::Suggestions};
use crate::{
    Document, Pointer,
    model::{entries, security_requirement_lists},
};

pub(super) fn check(document: &Document) -> Vec<Finding> {
    let root = document.value();
    let schemes = root.pointer("/components/securitySchemes");
    let is_known = |name: &str| schemes.and_then(|schemes| schemes.get(name)).is_some();
    let mut suggestions = Suggestions::new(entries(schemes).map(|(name, _)| name.as_str()));
    security_requirement_lists(root)
        .into_iter()
        .flat_map(|(at, requirements)| {
            requirements.iter().enumerate().flat_map(move |(index, requirement)| {
                let at = at.child(index);
                entries(Some(requirement)).map(move |(name, _)| (at.child(name), name.as_str()))
            })
        })
        .filter(|(_, name)| !is_known(name))
        .map(|(at, name)| unknown_scheme(at, name, suggestions.closest(name)))
        .collect()
}

fn unknown_scheme(at: Pointer, name: &str, suggestion: Option<&str>) -> Finding {
    let missing = format!("Can't find security scheme {name}.");
    match suggestion {
        Some(suggestion) => {
            let fix = Fix::rename("Fix", at.clone(), suggestion);
            Finding::error(at, format!("{missing} Did you mean {suggestion}?")).with_fix(Some(fix))
        }
        None => Finding::error(at, missing),
    }
}
