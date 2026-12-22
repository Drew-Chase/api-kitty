use serde_json::{Map, Value};

use super::plan::nest;
use crate::{Pointer, SpecError, pointer::array_index};

#[derive(Clone, Debug)]
pub(crate) enum Change {
    Replace {
        at: Pointer,
        value: Value,
    },
    Insert {
        parent: Pointer,
        index: usize,
        key: Option<String>,
        value: Value,
    },
    Remove {
        at: Pointer,
    },
    Rename {
        at: Pointer,
        key: String,
    },
    Copy {
        from: Pointer,
        parent: Pointer,
        keys: Vec<String>,
    },
}

impl Change {
    pub fn target(&self) -> &Pointer {
        match self {
            Self::Replace { at, .. } | Self::Remove { at } | Self::Rename { at, .. } => at,
            Self::Insert { parent, .. } | Self::Copy { parent, .. } => parent,
        }
    }

    pub fn is_replacement(&self) -> bool {
        matches!(self, Self::Replace { .. })
    }

    pub fn apply_to_value(&self, root: &mut Value) -> Result<(), SpecError> {
        match self {
            Self::Replace { at, value } => *find(root, at)? = value.clone(),
            Self::Insert {
                parent,
                index,
                key,
                value,
            } => insert(find(root, parent)?, *index, key.as_deref(), value.clone()),
            Self::Remove { at } => remove(root, at)?,
            Self::Rename { at, key } => rename(root, at, key)?,
            Self::Copy { from, parent, keys } => {
                let value = find(root, from)?.clone();
                let (first, rest) = keys.split_first().ok_or_else(|| SpecError::NotFound(parent.clone()))?;
                insert(find(root, parent)?, usize::MAX, Some(first), nest(rest, value));
            }
        }
        Ok(())
    }
}

fn find<'a>(root: &'a mut Value, at: &Pointer) -> Result<&'a mut Value, SpecError> {
    at.lookup_mut(root).ok_or_else(|| SpecError::NotFound(at.clone()))
}

fn insert(container: &mut Value, index: usize, key: Option<&str>, value: Value) {
    if container.is_null() {
        *container = match key {
            Some(_) => Value::Object(Map::new()),
            None => Value::Array(Vec::new()),
        };
    }
    match (container, key) {
        (Value::Object(entries), Some(key)) => {
            entries.shift_insert(index.min(entries.len()), key.to_owned(), value);
        }
        (Value::Array(items), None) => items.insert(index.min(items.len()), value),
        _ => {}
    }
}

fn remove(root: &mut Value, at: &Pointer) -> Result<(), SpecError> {
    let missing = || SpecError::NotFound(at.clone());
    let parent = at.parent().ok_or_else(missing)?;
    let key = at.last().ok_or_else(missing)?;
    match find(root, &parent)? {
        Value::Object(entries) => entries.shift_remove(key).map(drop),
        Value::Array(items) => array_index(key)
            .filter(|index| *index < items.len())
            .map(|index| drop(items.remove(index))),
        _ => None,
    }
    .ok_or_else(missing)
}

fn rename(root: &mut Value, at: &Pointer, new_key: &str) -> Result<(), SpecError> {
    let not_a_key = || SpecError::NotAKey(at.clone());
    let parent = at.parent().ok_or_else(not_a_key)?;
    let old_key = at.last().ok_or_else(not_a_key)?;
    let Value::Object(entries) = find(root, &parent)? else {
        return Err(not_a_key());
    };
    if !entries.contains_key(old_key) {
        return Err(SpecError::NotFound(at.clone()));
    }
    if entries.contains_key(new_key) {
        return Err(SpecError::AlreadyExists(parent.child(new_key)));
    }
    let renamed = std::mem::take(entries).into_iter().map(|(key, value)| {
        let key = if key == old_key { new_key.to_owned() } else { key };
        (key, value)
    });
    *entries = renamed.collect();
    Ok(())
}
