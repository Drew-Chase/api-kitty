use serde_json::Value;

const LONGEST_TEXT: usize = 20_000;
const MOST_PARAGRAPHS: usize = 200;
const DEEPEST_LINK: usize = 6;
const MOST_LINKS: usize = 8;
const SCHEMA_PREFIX: &str = "#/components/schemas/";

pub(super) fn paragraphs(description: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    let shown = description.chars().take(LONGEST_TEXT);
    let cleaned: String = shown.filter(|c| !c.is_control() || *c == '\n').collect();
    for line in cleaned.split('\n').map(str::trim) {
        if line.is_empty() {
            finish(&mut current, &mut found);
            continue;
        }
        if is_list_item(line) {
            finish(&mut current, &mut found);
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(line);
        if found.len() >= MOST_PARAGRAPHS {
            break;
        }
    }
    finish(&mut current, &mut found);
    found.truncate(MOST_PARAGRAPHS);
    if description.chars().nth(LONGEST_TEXT).is_some() {
        found.push("The rest of this text is in the source view.".to_owned());
    }
    found
}

fn finish(current: &mut String, found: &mut Vec<String>) {
    if !current.is_empty() {
        found.push(std::mem::take(current));
    }
}

fn is_list_item(line: &str) -> bool {
    let numbered = line
        .split_once(". ")
        .is_some_and(|(number, _)| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()));
    line.starts_with("- ") || line.starts_with("* ") || numbered
}

pub(super) fn linked_schemas(schema: &Value) -> Vec<String> {
    let mut names = Vec::new();
    collect(schema, DEEPEST_LINK, &mut names);
    names
}

fn collect(schema: &Value, depth: usize, names: &mut Vec<String>) {
    let Some(depth) = depth.checked_sub(1) else { return };
    if names.len() >= MOST_LINKS {
        return;
    }
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        if let Some(name) = reference.strip_prefix(SCHEMA_PREFIX) {
            let name = name.replace("~1", "/").replace("~0", "~");
            if !names.contains(&name) {
                names.push(name);
            }
        }
        return;
    }
    let single = ["items", "additionalProperties", "not"]
        .into_iter()
        .filter_map(|key| schema.get(key));
    let lists = ["allOf", "oneOf", "anyOf"]
        .into_iter()
        .filter_map(|key| schema.get(key)?.as_array())
        .flatten();
    let properties = schema.get("properties").and_then(Value::as_object);
    let properties = properties.into_iter().flat_map(|properties| properties.values());
    for child in single.chain(lists).chain(properties) {
        if names.len() >= MOST_LINKS {
            return;
        }
        collect(child, depth, names);
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/docs/describe.rs"]
mod tests;
