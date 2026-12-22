use std::ops::Range;

use kitten_spec::{Document, Format, Pointer};
use serde_json::{Map, Value};

use super::place::endpoint_at;
use crate::state::OperationKey;

const LONGEST_LINE: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Excerpt {
    pub text: String,
    pub lines: Vec<ExcerptLine>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExcerptLine {
    pub number: usize,
    pub range: Range<usize>,
}

impl Excerpt {
    pub fn read(spec: &Document, key: &OperationKey, format: Format) -> Option<Self> {
        if format != spec.format() {
            return Some(Self::of_text(&converted(spec, key, format)?));
        }
        let endpoint = endpoint_at(spec, key)?;
        let path = endpoint.parent()?;
        let start = spec.line_of(&path)?;
        let blocks = [
            Some(start..start + 1),
            lines_of(spec, &path.child("parameters")),
            lines_of(spec, &endpoint),
        ];
        let is_shown = |number: usize| blocks.iter().flatten().any(|block| block.contains(&number));
        let numbered = (1..).zip(spec.text().lines());
        Some(Self::of_lines(
            numbered.filter(|(number, _)| is_shown(*number)).collect(),
        ))
    }

    fn of_text(text: &str) -> Self {
        Self::of_lines((1..).zip(text.lines()).collect())
    }

    fn of_lines(numbered: Vec<(usize, &str)>) -> Self {
        let indents = numbered.iter().filter(|(_, line)| !line.trim().is_empty());
        let indent = indents.map(|(_, line)| indent_of(line)).min().unwrap_or(0);
        let mut excerpt = Self::default();
        for (number, line) in numbered {
            let start = excerpt.text.len();
            excerpt.text.push_str(clipped(line.get(indent..).unwrap_or_default()));
            let range = start..excerpt.text.len();
            excerpt.lines.push(ExcerptLine { number, range });
            excerpt.text.push('\n');
        }
        excerpt
    }

    pub fn line(&self, index: usize) -> &str {
        &self.text[self.lines[index].range.clone()]
    }

    pub fn widest(&self) -> Option<usize> {
        (0..self.lines.len()).max_by_key(|index| self.lines[*index].range.len())
    }

    pub fn changed_since(&self, before: &Self) -> Range<usize> {
        let (now, then) = (self.lines.len(), before.lines.len());
        let shorter = now.min(then);
        let same_start = (0..shorter)
            .take_while(|index| self.line(*index) == before.line(*index))
            .count();
        let same_end = (0..shorter - same_start)
            .take_while(|back| self.line(now - 1 - back) == before.line(then - 1 - back))
            .count();
        same_start..now - same_end
    }
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches([' ', '\t']).len()
}

fn clipped(line: &str) -> &str {
    match line.char_indices().nth(LONGEST_LINE) {
        Some((end, _)) => &line[..end],
        None => line,
    }
}

fn lines_of(spec: &Document, at: &Pointer) -> Option<Range<usize>> {
    let start = spec.line_of(at)?;
    let is_inside = |line: usize| spec.pointer_at_line(line).is_some_and(|found| found.starts_with(at));
    let mut inside = start;
    let mut step = 1;
    while is_inside(inside + step) {
        inside += step;
        step *= 2;
    }
    let mut outside = inside + step;
    while outside - inside > 1 {
        let middle = inside + (outside - inside) / 2;
        match is_inside(middle) {
            true => inside = middle,
            false => outside = middle,
        }
    }
    Some(start..outside)
}

fn converted(spec: &Document, key: &OperationKey, format: Format) -> Option<String> {
    let endpoint = endpoint_at(spec, key)?;
    let shared = endpoint.parent()?.child("parameters");
    let mut path = Map::new();
    if let Some(parameters) = spec.get(&shared) {
        path.insert("parameters".to_owned(), parameters.clone());
    }
    path.insert(key.method.key().to_owned(), spec.get(&endpoint)?.clone());
    let mut root = Map::new();
    root.insert(key.path.clone(), Value::Object(path));
    let root = Value::Object(root);
    match format {
        Format::Json => serde_json::to_string_pretty(&root).ok(),
        Format::Yaml => {
            let mut written = Document::new_spec("", Format::Yaml);
            written.set(&Pointer::root(), root).ok()?;
            Some(written.text().to_owned())
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/endpoint_editor/excerpt.rs"]
mod tests;
