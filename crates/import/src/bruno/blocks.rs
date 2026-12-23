use crate::collection::Field;

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Block {
    pub name: String,
    pub text: String,
}

#[derive(Debug, Default)]
pub(crate) struct Blocks {
    pub blocks: Vec<Block>,
    pub rest: String,
}

impl Blocks {
    pub fn read(text: &str) -> Result<Self, String> {
        let mut found = Self::default();
        let mut lines = text.lines().enumerate();
        while let Some((number, line)) = lines.next() {
            let Some((name, close)) = opening(line) else {
                found.rest.push_str(line);
                found.rest.push('\n');
                continue;
            };
            let may_quote = !holds_text(name);
            let mut is_quoted = false;
            let mut body = Vec::new();
            loop {
                let Some((_, line)) = lines.next() else {
                    return Err(format!("line {}: The {name} block isn't closed.", number + 1));
                };
                if !is_quoted && line.trim_end() == close {
                    break;
                }
                if may_quote && line.matches("'''").count() % 2 == 1 {
                    is_quoted = !is_quoted;
                }
                body.push(line.strip_prefix("  ").unwrap_or(line));
            }
            found.blocks.push(Block {
                name: name.to_owned(),
                text: body.join("\n"),
            });
        }
        Ok(found)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        let found = self.blocks.iter().find(|block| block.name == name);
        found.map(|block| block.text.as_str())
    }

    pub fn fields(&self, name: &str) -> Vec<Field> {
        self.text(name).map(fields).unwrap_or_default()
    }

    pub fn inside(&self, name: &str) -> Result<Self, String> {
        self.text(name).map_or_else(|| Ok(Self::default()), Self::read)
    }
}

fn opening(line: &str) -> Option<(&str, &'static str)> {
    let line = line.trim_end();
    let (name, close) = match line.strip_suffix('{') {
        Some(name) => (name, "}"),
        None => (line.strip_suffix('[')?, "]"),
    };
    let name = name.trim_end().trim_end_matches(':');
    let is_name = !name.is_empty() && !name.contains(char::is_whitespace) && !name.contains(['{', '[']);
    is_name.then_some((name, close))
}

fn holds_text(name: &str) -> bool {
    let is_form = ["body:form-urlencoded", "body:multipart-form", "body:file"].contains(&name);
    let is_text = name.starts_with("body:") || name.starts_with("script:") || name == "tests" || name == "docs";
    is_text && !is_form
}

pub(crate) fn names(text: &str) -> Vec<String> {
    text.split([',', '\n'])
        .map(|name| name.trim().trim_start_matches('~').to_owned())
        .filter(|name| !name.is_empty() && !name.starts_with('@'))
        .collect()
}

pub(crate) fn value_of(fields: &[Field], name: &str) -> String {
    let found = fields.iter().find(|field| field.enabled && field.name == name);
    found.map(|field| field.value.clone()).unwrap_or_default()
}

pub(crate) fn fields(text: &str) -> Vec<Field> {
    let mut found = Vec::new();
    let mut description = None;
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let line = line.trim();
        if let Some(annotation) = line.strip_prefix('@') {
            description = argument_of(annotation, "description").or(description);
            continue;
        }
        let Some((name, enabled, value)) = pair(line) else {
            continue;
        };
        let value = match value.strip_prefix("'''") {
            Some(start) => quoted(start, &mut lines),
            None => value.to_owned(),
        };
        found.push(Field {
            name,
            value,
            description: description.take(),
            enabled,
        });
    }
    found
}

fn pair(line: &str) -> Option<(String, bool, &str)> {
    let (line, enabled) = match line.strip_prefix('~') {
        Some(rest) => (rest, false),
        None => (line, true),
    };
    if let Some(quoted) = line.strip_prefix('"') {
        let end = closing_quote(quoted)?;
        let name = quoted[..end].replace("\\\"", "\"");
        let value = quoted[end + 1..].trim_start().strip_prefix(':')?;
        return Some((name, enabled, value.trim()));
    }
    let (name, value) = line.split_once(':')?;
    let name = name.trim();
    (!name.is_empty()).then(|| (name.to_owned(), enabled, value.trim()))
}

fn closing_quote(text: &str) -> Option<usize> {
    let quotes = text.match_indices('"').map(|(at, _)| at);
    quotes.into_iter().find(|at| !text[..*at].ends_with('\\'))
}

fn quoted<'a>(start: &str, lines: &mut impl Iterator<Item = &'a str>) -> String {
    if let Some((whole, _)) = start.split_once("'''") {
        return whole.to_owned();
    }
    let mut inside = Vec::new();
    if !start.trim().is_empty() {
        inside.push(start);
    }
    for line in lines {
        if let Some((last, _)) = line.split_once("'''") {
            if !last.trim().is_empty() {
                inside.push(last);
            }
            break;
        }
        inside.push(line);
    }
    let indents = inside.iter().filter(|line| !line.trim().is_empty());
    let indent = indents
        .map(|line| line.len() - line.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);
    let lines: Vec<&str> = inside.iter().map(|line| line.get(indent..).unwrap_or("")).collect();
    lines.join("\n")
}

pub(crate) fn argument_of(text: &str, name: &str) -> Option<String> {
    let inside = text.split_once(&format!("{name}("))?.1;
    let inside = inside.rsplit_once(')')?.0.trim();
    let bare = ["'''", "'", "\""]
        .iter()
        .find_map(|quote| inside.strip_prefix(quote)?.strip_suffix(quote));
    Some(bare.unwrap_or(inside).replace("\\\"", "\""))
}

#[cfg(test)]
#[path = "../../tests/bruno/blocks.rs"]
mod tests;
