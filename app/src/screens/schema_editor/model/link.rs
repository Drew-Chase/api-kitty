use std::fmt::Write;

use url::form_urlencoded;

const SCHEMAS: &str = "#/components/schemas/";

pub fn linked_schema(reference: &str) -> Option<String> {
    let written = reference.strip_prefix(SCHEMAS).filter(|name| !name.contains('/'))?;
    let decoded = decode(written)?;
    Some(decoded.replace("~1", "/").replace("~0", "~"))
}

pub fn link_to(name: &str) -> String {
    encode(&["components", "schemas", name])
}

pub fn encode<S: AsRef<str>>(segments: &[S]) -> String {
    let mut fragment = String::from("#");
    for segment in segments {
        fragment.push('/');
        for character in segment.as_ref().replace('~', "~0").replace('/', "~1").chars() {
            match character {
                ' ' | '"' | '%' | '<' | '>' | '\\' | '^' | '`' | '{' | '|' | '}' | '#' => {
                    let _ = write!(fragment, "%{:02X}", character as u32);
                }
                plain => fragment.push(plain),
            }
        }
    }
    fragment
}

pub fn short_name(reference: &str) -> String {
    linked_schema(reference).unwrap_or_else(|| {
        let last = reference.rsplit('/').next().unwrap_or_default();
        if last.is_empty() { reference } else { last }.to_owned()
    })
}

fn decode(text: &str) -> Option<String> {
    let pair = format!("name={}", text.replace('+', "%2B").replace('&', "%26"));
    let (_, value) = form_urlencoded::parse(pair.as_bytes()).next()?;
    Some(value.into_owned())
}

#[cfg(test)]
#[path = "../../../../tests/screens/schema_editor/model/link.rs"]
mod tests;
