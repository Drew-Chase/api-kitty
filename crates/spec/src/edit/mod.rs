mod block;
mod carry;
mod change;
mod flow;
mod locate;
mod plan;
mod quoting;
mod render;
mod splice;
mod style;

use serde_json::Value;

pub(crate) use change::Change;
pub(crate) use plan::changes_to_set;

use crate::{
    Format, Pointer, SpecError,
    syntax::{self, Child, Collection, Kind, Layout, Node, Parsed, Shape},
};
use locate::{Missing, Place, locate};
use splice::Splice;
use style::Style;

pub(crate) struct Draft {
    pub text: String,
    pub parsed: Parsed,
    format: Format,
}

impl Draft {
    pub fn new(text: String, parsed: Parsed, format: Format) -> Self {
        Self { text, parsed, format }
    }

    pub fn apply_all(&mut self, changes: Vec<Change>) -> Result<(), SpecError> {
        let (independent, ordered): (Vec<_>, Vec<_>) = changes.into_iter().partition(Change::is_replacement);
        if !independent.is_empty() {
            self.apply_together(&independent, Sharing::Refuse)?;
        }
        ordered
            .into_iter()
            .try_for_each(|change| self.apply_together(&[change], Sharing::Refuse))
    }

    pub fn apply_to_shared(&mut self, changes: &[Change]) -> Result<(), SpecError> {
        self.apply_together(changes, Sharing::Allow)
    }

    fn apply_together(&mut self, changes: &[Change], sharing: Sharing) -> Result<(), SpecError> {
        let Some(first) = changes.first() else { return Ok(()) };
        let mut expected = self.parsed.value.clone();
        for change in changes {
            change.apply_to_value(&mut expected)?;
        }
        let style = Style::detect(&self.text, self.format, &self.parsed.root);
        let candidate = [style.clone(), style.cautious()]
            .iter()
            .map(|style| self.candidate(changes, sharing, style, &expected))
            .find(|candidate| !matches!(candidate, Ok(None)));
        let (text, parsed) = candidate
            .transpose()?
            .flatten()
            .ok_or_else(|| SpecError::UnsafeEdit(first.target().clone()))?;
        self.text = text;
        self.parsed = parsed;
        Ok(())
    }

    fn candidate(
        &self,
        changes: &[Change],
        sharing: Sharing,
        style: &Style,
        expected: &Value,
    ) -> Result<Option<(String, Parsed)>, SpecError> {
        let editor = Editor {
            text: &self.text,
            parsed: &self.parsed,
            style,
            sharing,
        };
        let mut splices = Vec::new();
        for change in changes {
            splices.extend(editor.splices(change)?);
        }
        let Some(text) = splice::apply(&self.text, splices) else {
            return Ok(None);
        };
        let parsed = syntax::parse(&text, self.format).ok();
        Ok(parsed
            .filter(|parsed| parsed.value == *expected)
            .map(|parsed| (text, parsed)))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Sharing {
    Refuse,
    Allow,
}

struct Editor<'a> {
    text: &'a str,
    parsed: &'a Parsed,
    style: &'a Style,
    sharing: Sharing,
}

impl Editor<'_> {
    fn splices(&self, change: &Change) -> Result<Vec<Splice>, SpecError> {
        match change {
            Change::Replace { at, value } => self.replace(at, value),
            Change::Insert {
                parent,
                index,
                key,
                value,
            } => self.insert(parent, *index, key.as_deref(), value),
            Change::Remove { at } => self.remove(at),
            Change::Rename { at, key } => self.rename(at, key),
            Change::Copy { from, parent, keys } => self.copy(from, parent, keys),
        }
    }

    fn replace(&self, at: &Pointer, value: &Value) -> Result<Vec<Splice>, SpecError> {
        match locate(self.parsed, at) {
            Ok(place) if self.may_edit(&place, true) => Ok(self.replace_node(&place, value)),
            Ok(_) => Err(SpecError::Shared(at.clone())),
            Err(_) if self.sharing == Sharing::Allow => Ok(Vec::new()),
            Err(Missing::Merged) => self.override_merged(at, value),
            Err(missing) => Err(missing.into_error(at)),
        }
    }

    fn override_merged(&self, at: &Pointer, value: &Value) -> Result<Vec<Splice>, SpecError> {
        let parent = at.parent().unwrap_or_default();
        self.insert(&parent, usize::MAX, at.last(), value)
    }

    fn insert(
        &self,
        parent: &Pointer,
        index: usize,
        key: Option<&str>,
        value: &Value,
    ) -> Result<Vec<Splice>, SpecError> {
        let place = self.editable(parent, true)?;
        if matches!(place.node.kind, Kind::Alias(_)) {
            return Err(SpecError::Shared(parent.clone()));
        }
        let populated = place.node.collection().filter(|parent| !parent.children.is_empty());
        let Some(collection) = populated else {
            return Ok(self.replace_node(&place, &container_of(key, value)));
        };
        let index = index.min(collection.children.len());
        match collection.layout {
            Layout::Block => Ok(block::insert(self.text, self.style, collection, index, key, value)),
            Layout::Flow => Ok(flow::insert(self.text, self.style, collection, index, key, value)),
            Layout::UnbracedPair => Err(SpecError::UnsafeEdit(parent.clone())),
        }
    }

    fn remove(&self, at: &Pointer) -> Result<Vec<Splice>, SpecError> {
        let place = self.editable(at, false)?;
        let (Some((collection, index)), Some(parent)) = (place.owner, at.parent()) else {
            return Err(SpecError::UnsafeEdit(at.clone()));
        };
        if collection.children.len() == 1 {
            return Ok(self.replace_node(&self.editable(&parent, true)?, &empty(collection.shape)));
        }
        let keeps_leading_comments = parent.segments().is_empty() && index == 0;
        match collection.layout {
            Layout::Block => Ok(block::remove(
                self.text,
                self.style,
                collection,
                index,
                keeps_leading_comments,
            )),
            Layout::Flow => Ok(flow::remove(self.text, collection, index)),
            Layout::UnbracedPair => Err(SpecError::UnsafeEdit(at.clone())),
        }
    }

    fn rename(&self, at: &Pointer, new_key: &str) -> Result<Vec<Splice>, SpecError> {
        let place = self.editable(at, false)?;
        let key = place.child().and_then(|child| child.key.as_ref());
        let key = key.ok_or_else(|| SpecError::NotAKey(at.clone()))?;
        let in_flow = place.owner.is_some_and(|(parent, _)| parent.layout != Layout::Block);
        let written = quoting::key(new_key, self.style, Some(key.style), in_flow);
        Ok(vec![Splice::replace(key.start..key.end, written)])
    }

    fn copy(&self, from: &Pointer, parent: &Pointer, keys: &[String]) -> Result<Vec<Splice>, SpecError> {
        let source = self.editable(from, false)?;
        let target = self.editable(parent, true)?;
        let carried = carry::copy(self.text, self.style, &source, target.node, keys);
        if let Some(splices) = carried {
            return Ok(splices);
        }
        let value = from.lookup(&self.parsed.value).cloned().unwrap_or_default();
        let (first, rest) = keys
            .split_first()
            .ok_or_else(|| SpecError::UnsafeEdit(parent.clone()))?;
        self.insert(parent, usize::MAX, Some(first), &plan::nest(rest, value))
    }

    fn replace_node(&self, place: &Place, value: &Value) -> Vec<Splice> {
        match place.owner {
            None => block::replace_root(self.text, self.style, place.node, value),
            Some((parent, index)) if parent.layout == Layout::Block => {
                block::replace(self.text, self.style, parent, &parent.children[index], value)
            }
            Some((parent, index)) => vec![flow::replace(self.text, self.style, &parent.children[index], value)],
        }
    }

    fn editable(&self, at: &Pointer, touches_value: bool) -> Result<Place<'_>, SpecError> {
        let place = locate(self.parsed, at).map_err(|missing| missing.into_error(at))?;
        if self.may_edit(&place, touches_value) {
            Ok(place)
        } else {
            Err(SpecError::Shared(at.clone()))
        }
    }

    fn may_edit(&self, place: &Place, touches_value: bool) -> bool {
        let is_shared = place.inside_shared || (touches_value && place.is_shared);
        self.sharing == Sharing::Allow || !is_shared
    }
}

fn container_of(key: Option<&str>, value: &Value) -> Value {
    match key {
        Some(key) => Value::Object([(key.to_owned(), value.clone())].into_iter().collect()),
        None => Value::Array(vec![value.clone()]),
    }
}

fn empty(shape: Shape) -> Value {
    match shape {
        Shape::Mapping => Value::Object(Default::default()),
        Shape::Sequence => Value::Array(Vec::new()),
    }
}

#[cfg(test)]
#[path = "../../tests/edit/mod.rs"]
mod tests;
