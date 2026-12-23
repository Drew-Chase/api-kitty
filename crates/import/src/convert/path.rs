use super::{
    secrets::Secrets,
    variables::{Piece, pieces},
};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PathParameter {
    pub name: String,
    pub source: String,
    pub is_variable: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Path {
    pub template: String,
    pub parameters: Vec<PathParameter>,
}

pub(crate) fn read(raw: &str, secrets: &Secrets) -> Path {
    let mut path = Path {
        template: String::new(),
        parameters: Vec::new(),
    };
    for piece in pieces(raw) {
        match piece {
            Piece::Text(text) => add_text(&mut path, text, secrets),
            Piece::Variable(name) => add_parameter(&mut path, name, true),
        }
    }
    if !path.template.starts_with('/') {
        path.template.insert(0, '/');
    }
    path
}

fn add_text(path: &mut Path, text: &str, secrets: &Secrets) {
    for (index, segment) in text.split('/').enumerate() {
        if index > 0 {
            path.template.push('/');
        }
        let starts_segment = path.template.is_empty() || path.template.ends_with('/');
        let named = segment
            .strip_prefix(':')
            .or_else(|| segment.strip_prefix('{')?.strip_suffix('}'))
            .filter(|name| starts_segment && !name.is_empty() && !name.contains(['{', '}']));
        match named {
            Some(name) => add_parameter(path, name, false),
            None => path.template.push_str(&literal(&secrets.clean_name(segment))),
        }
    }
}

fn literal(text: &str) -> String {
    text.replace('{', "%7B").replace('}', "%7D").replace(' ', "%20")
}

fn add_parameter(path: &mut Path, source: &str, is_variable: bool) {
    let base: String = source
        .chars()
        .map(|character| {
            if matches!(character, '{' | '}' | '/' | '?' | '#') {
                '_'
            } else {
                character
            }
        })
        .collect();
    let taken = |name: &str| path.parameters.iter().any(|parameter| parameter.name == name);
    let mut name = base.clone();
    let mut number = 2;
    while taken(&name) {
        name = format!("{base}{number}");
        number += 1;
    }
    path.template.push_str(&format!("{{{name}}}"));
    path.parameters.push(PathParameter {
        name,
        source: source.to_owned(),
        is_variable,
    });
}

pub(crate) fn shape(template: &str) -> String {
    let mut shape = String::with_capacity(template.len());
    let mut inside = false;
    for character in template.chars() {
        match character {
            '{' => {
                inside = true;
                shape.push('{');
            }
            '}' => {
                inside = false;
                shape.push('}');
            }
            _ if inside => {}
            _ => shape.push(character),
        }
    }
    shape
}

pub(crate) fn names(template: &str) -> Vec<String> {
    let opened = template.split('{').skip(1);
    opened
        .filter_map(|part| part.split_once('}'))
        .map(|(name, _)| name.to_owned())
        .collect()
}

#[cfg(test)]
#[path = "../../tests/convert/path.rs"]
mod tests;
