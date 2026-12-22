use kitten_spec::Pointer;

pub fn linked_schema(reference: &str) -> Option<String> {
    let target = Pointer::from_fragment(reference)?;
    match target.segments() {
        [components, schemas, name] if components == "components" && schemas == "schemas" => Some(name.clone()),
        _ => None,
    }
}

pub fn link_to(name: &str) -> String {
    let schemas = Pointer::root().child("components").child("schemas");
    schemas.child(name).to_fragment()
}

pub fn moved(at: &Pointer, from: &Pointer, to: &Pointer) -> Pointer {
    if !at.starts_with(from) {
        return at.clone();
    }
    let inside = &at.segments()[from.segments().len()..];
    inside.iter().fold(to.clone(), |at, segment| at.child(segment))
}

pub fn short_name(reference: &str) -> String {
    linked_schema(reference).unwrap_or_else(|| {
        let last = reference.rsplit('/').next().unwrap_or_default();
        if last.is_empty() { reference } else { last }.to_owned()
    })
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/link.rs"]
mod tests;
