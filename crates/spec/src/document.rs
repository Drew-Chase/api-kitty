use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::{
    Fix, Format, OpenApiVersion, Pointer, Problem, Severity, SpecError,
    edit::{Change, Draft, changes_to_set},
    files,
    history::History,
    references,
    syntax::{self, Kind, LineIndex, Node, Parsed, SyntaxError},
};

#[derive(Clone, Debug)]
pub struct Document {
    format: Format,
    path: Option<PathBuf>,
    text: String,
    saved_text: String,
    parsed: Parsed,
    parsed_lines: LineIndex,
    syntax_error: Option<Problem>,
    history: History,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiskChange {
    None,
    Loaded,
    HeldBack,
}

impl Document {
    pub fn parse(text: impl Into<String>, format: Format) -> Result<Self, SpecError> {
        let text = text.into();
        let mut document = Self {
            format,
            path: None,
            saved_text: text.clone(),
            parsed: Parsed::empty(),
            parsed_lines: LineIndex::new(""),
            text: String::new(),
            syntax_error: None,
            history: History::default(),
        };
        document.show(text);
        match document.value().get("swagger") {
            Some(_) => Err(SpecError::Swagger2),
            None => Ok(document),
        }
    }

    pub fn open(path: &Path) -> Result<Self, SpecError> {
        let text = files::read(path)?;
        let format = files::format_of(path, &text);
        let mut document = Self::parse(text, format)?;
        document.path = Some(path.to_owned());
        Ok(document)
    }

    pub fn new_spec(title: &str, format: Format) -> Self {
        let mut document = Self::blank(format);
        let content = json!({
            "openapi": "3.1.0",
            "info": { "title": title, "version": "0.1.0" },
            "paths": {},
        });
        if document.set(&Pointer::root(), content).is_ok() {
            document.saved_text = document.text.clone();
            document.history = History::default();
        }
        document
    }

    pub fn imported(content: Value, format: Format) -> Result<Self, SpecError> {
        let mut document = Self::blank(format);
        document.set(&Pointer::root(), content)?;
        document.history = History::default();
        Ok(document)
    }

    pub fn imported_text(text: impl Into<String>, format: Format) -> Result<Self, SpecError> {
        let mut document = Self::parse(text, format)?;
        document.saved_text = String::new();
        Ok(document)
    }

    fn blank(format: Format) -> Self {
        Self {
            format,
            path: None,
            text: String::new(),
            saved_text: String::new(),
            parsed: Parsed::empty(),
            parsed_lines: LineIndex::new(""),
            syntax_error: None,
            history: History::default(),
        }
    }

    pub fn save(&mut self) -> Result<(), SpecError> {
        let path = self.path.clone().ok_or(SpecError::NoPath)?;
        if path.exists() && self.changed_on_disk()? {
            return Err(SpecError::ChangedOnDisk(path));
        }
        self.overwrite()
    }

    pub fn overwrite(&mut self) -> Result<(), SpecError> {
        let path = self.path.as_deref().ok_or(SpecError::NoPath)?;
        files::write(path, &self.text)?;
        self.saved_text = self.text.clone();
        Ok(())
    }

    pub fn save_as(&mut self, path: &Path) -> Result<(), SpecError> {
        files::check_extension(path, self.format)?;
        files::write(path, &self.text)?;
        self.saved_text = self.text.clone();
        self.path = Some(path.to_owned());
        Ok(())
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn version(&self) -> Option<OpenApiVersion> {
        OpenApiVersion::of(self.value())
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn value(&self) -> &Value {
        &self.parsed.value
    }

    pub fn syntax_error(&self) -> Option<&Problem> {
        self.syntax_error.as_ref()
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        let text = text.into();
        if text == self.text {
            return;
        }
        self.history.record(&self.text, &text);
        self.show(text);
    }

    pub fn is_dirty(&self) -> bool {
        self.text != self.saved_text
    }

    pub fn changed_on_disk(&self) -> Result<bool, SpecError> {
        let path = self.path.as_deref().ok_or(SpecError::NoPath)?;
        files::differs(path, &self.saved_text)
    }

    pub fn reload(&mut self) -> Result<(), SpecError> {
        let path = self.path.as_deref().ok_or(SpecError::NoPath)?;
        let text = files::read(path)?;
        self.saved_text = text.clone();
        self.set_text(text);
        Ok(())
    }

    pub fn follow_disk(&mut self) -> Result<DiskChange, SpecError> {
        let path = self.path.as_deref().ok_or(SpecError::NoPath)?;
        let text = files::read(path)?;
        if text == self.saved_text {
            return Ok(DiskChange::None);
        }
        if text == self.text {
            self.saved_text = text;
            return Ok(DiskChange::Loaded);
        }
        if self.is_dirty() {
            return Ok(DiskChange::HeldBack);
        }
        let parsed = self.parse_whole(&text)?;
        self.history.record(&self.text, &text);
        self.saved_text = text.clone();
        self.text = text;
        self.accept(parsed);
        Ok(DiskChange::Loaded)
    }

    fn parse_whole(&self, text: &str) -> Result<Parsed, SpecError> {
        let parsed = syntax::parse(text, self.format).map_err(|error| syntax_failure(text, error))?;
        if parsed.value.get("swagger").is_some() {
            return Err(SpecError::Swagger2);
        }
        if !parsed.value.is_object() {
            return Err(SpecError::Syntax {
                line: 1,
                message: "The file is empty or isn't a spec.".to_owned(),
            });
        }
        Ok(parsed)
    }

    pub fn saved_text(&self) -> &str {
        &self.saved_text
    }

    pub fn set_text_over(&mut self, text: impl Into<String>, saved_text: impl Into<String>) {
        self.saved_text = saved_text.into();
        self.set_text(text);
    }

    pub fn undo(&mut self) -> bool {
        let restored = self.history.undo(&self.text);
        self.show_restored(restored)
    }

    pub fn redo(&mut self) -> bool {
        let restored = self.history.redo(&self.text);
        self.show_restored(restored)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    pub fn as_one_step<T, E>(&mut self, change: impl FnOnce(&mut Self) -> Result<T, E>) -> Result<T, E> {
        let before = self.clone();
        let outcome = change(self);
        if outcome.is_err() {
            *self = before;
            return outcome;
        }
        self.history = before.history;
        if self.text != before.text {
            self.history.record(&before.text, &self.text);
        }
        outcome
    }

    fn show_restored(&mut self, text: Option<String>) -> bool {
        let is_restored = text.is_some();
        if let Some(text) = text {
            self.show(text);
        }
        is_restored
    }

    fn show(&mut self, text: String) {
        self.text = text;
        match syntax::parse(&self.text, self.format) {
            Ok(parsed) => self.accept(parsed),
            Err(error) => self.syntax_error = Some(syntax_problem(&self.text, error)),
        }
    }

    fn accept(&mut self, parsed: Parsed) {
        self.parsed = parsed;
        self.parsed_lines = LineIndex::new(&self.text);
        self.syntax_error = None;
    }

    pub fn get(&self, at: &Pointer) -> Option<&Value> {
        at.lookup(self.value())
    }

    pub fn resolve(&self, at: &Pointer) -> Option<(Pointer, &Value)> {
        references::resolve(self.value(), at)
    }

    pub fn set(&mut self, at: &Pointer, value: Value) -> Result<(), SpecError> {
        self.edit(|draft| {
            let changes = changes_to_set(&draft.parsed.value, at, value)?;
            draft.apply_all(changes)
        })
    }

    pub fn remove(&mut self, at: &Pointer) -> Result<(), SpecError> {
        self.edit(|draft| draft.apply_all(vec![Change::Remove { at: at.clone() }]))
    }

    pub fn rename(&mut self, at: &Pointer, new_key: &str) -> Result<(), SpecError> {
        if at.last() == Some(new_key) && self.get(at).is_some() {
            return Ok(());
        }
        self.edit(|draft| {
            draft.apply_all(vec![Change::Rename {
                at: at.clone(),
                key: new_key.to_owned(),
            }])
        })
    }

    pub fn apply_fix(&mut self, fix: &Fix) -> Result<(), SpecError> {
        self.edit(|draft| {
            let changes = fix.changes(&draft.parsed.value)?;
            draft.apply_all(changes)
        })
    }

    pub(crate) fn edit<T>(&mut self, change: impl FnOnce(&mut Draft) -> Result<T, SpecError>) -> Result<T, SpecError> {
        if let Some(problem) = &self.syntax_error {
            return Err(SpecError::Syntax {
                line: problem.line,
                message: problem.message.clone(),
            });
        }
        let mut draft = Draft::new(self.text.clone(), self.parsed.clone(), self.format);
        let outcome = change(&mut draft)?;
        if draft.text != self.text {
            self.history.record(&self.text, &draft.text);
            self.text = draft.text;
            self.accept(draft.parsed);
        }
        Ok(outcome)
    }

    pub fn line_of(&self, at: &Pointer) -> Option<usize> {
        self.get(at)?;
        let mut node = &self.parsed.root;
        let mut offset = node.start;
        for segment in at.segments() {
            let Kind::Collection(collection) = &node.kind else {
                break;
            };
            let Some(index) = collection.position(segment) else {
                break;
            };
            let child = &collection.children[index];
            offset = child.start;
            node = &child.node;
        }
        Some(self.parsed_lines.line_at(offset))
    }

    pub fn pointer_at_line(&self, line: usize) -> Option<Pointer> {
        self.parsed_lines
            .contains(line)
            .then(|| self.deepest_at_line(&self.parsed.root, Pointer::root(), line))
    }

    fn deepest_at_line(&self, node: &Node, at: Pointer, line: usize) -> Pointer {
        let children = node
            .collection()
            .into_iter()
            .flat_map(|collection| &collection.children);
        let found = children.enumerate().find(|(_, child)| {
            let first = self.parsed_lines.line_at(child.start);
            let last = self.parsed_lines.line_at(child.end());
            (first..=last).contains(&line) && !child.is_merge()
        });
        let Some((index, child)) = found else { return at };
        let at = match child.key_text() {
            Some(key) => at.child(key),
            None => at.child(index),
        };
        let starts_here = self.parsed_lines.line_at(child.start) == line;
        if starts_here && child.key.is_some() {
            return at;
        }
        self.deepest_at_line(&child.node, at, line)
    }
}

pub fn parse_value(text: &str, format: Format) -> Result<Value, SpecError> {
    syntax::parse(text, format)
        .map(|parsed| parsed.value)
        .map_err(|error| syntax_failure(text, error))
}

fn syntax_failure(text: &str, error: SyntaxError) -> SpecError {
    SpecError::Syntax {
        line: LineIndex::new(text).line_at(error.offset.min(text.len())),
        message: error.message,
    }
}

fn syntax_problem(text: &str, error: SyntaxError) -> Problem {
    Problem {
        severity: Severity::Error,
        message: error.message,
        pointer: Pointer::root(),
        line: LineIndex::new(text).line_at(error.offset.min(text.len())),
        fix: None,
    }
}

#[cfg(test)]
#[path = "../tests/document.rs"]
mod tests;
