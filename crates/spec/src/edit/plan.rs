use serde_json::{Map, Value};

use super::Change;
use crate::{Pointer, SpecError, pointer::array_index, pointer::step};

const MAX_COMPARISONS: usize = 1_000_000;

pub(crate) fn changes_to_set(root: &Value, at: &Pointer, value: Value) -> Result<Vec<Change>, SpecError> {
    let mut existing = Pointer::root();
    let mut current = root;
    for (depth, segment) in at.segments().iter().enumerate() {
        let Some(next) = step(current, segment) else {
            let value = nest(&at.segments()[depth + 1..], value);
            return change_to_add(current, existing, segment, value).map(|change| vec![change]);
        };
        current = next;
        existing = existing.child(segment);
    }
    Ok(changes_between(at, current, &value))
}

pub(super) fn nest(keys: &[String], value: Value) -> Value {
    keys.iter().rev().fold(value, |inner, key| match key.as_str() {
        "-" => Value::Array(vec![inner]),
        _ => Value::Object([(key.clone(), inner)].into_iter().collect()),
    })
}

fn change_to_add(container: &Value, parent: Pointer, segment: &str, value: Value) -> Result<Change, SpecError> {
    let (index, key) = match container {
        Value::Object(entries) => (entries.len(), Some(segment.to_owned())),
        Value::Null if segment == "-" => (0, None),
        Value::Null => (0, Some(segment.to_owned())),
        Value::Array(items) if segment == "-" || array_index(segment) == Some(items.len()) => (items.len(), None),
        Value::Array(_) => return Err(SpecError::NotFound(parent.child(segment))),
        _ => return Err(SpecError::NotAContainer(parent)),
    };
    Ok(Change::Insert {
        parent,
        index,
        key,
        value,
    })
}

fn changes_between(at: &Pointer, old: &Value, new: &Value) -> Vec<Change> {
    if is_identical(old, new) {
        return Vec::new();
    }
    let changes = match (old, new) {
        (Value::Object(old), Value::Object(new)) if !old.is_empty() && !new.is_empty() => object_changes(at, old, new),
        (Value::Array(old), Value::Array(new)) if !old.is_empty() && !new.is_empty() => {
            Some(array_changes(at, old, new))
        }
        _ => None,
    };
    changes.unwrap_or_else(|| vec![replacement(at, new)])
}

fn replacement(at: &Pointer, value: &Value) -> Change {
    Change::Replace {
        at: at.clone(),
        value: value.clone(),
    }
}

fn object_changes(at: &Pointer, old: &Map<String, Value>, new: &Map<String, Value>) -> Option<Vec<Change>> {
    let kept: Vec<_> = old.keys().filter(|key| new.contains_key(*key)).collect();
    let keeps_order = new.keys().filter(|key| old.contains_key(*key)).eq(kept.iter().copied());
    if kept.is_empty() || !keeps_order {
        return None;
    }
    let updates = kept
        .iter()
        .flat_map(|key| changes_between(&at.child(key), &old[*key], &new[*key]));
    let removals = old
        .keys()
        .filter(|key| !new.contains_key(*key))
        .map(|key| Change::Remove { at: at.child(key) });
    let additions = new.iter().enumerate().filter(|(_, (key, _))| !old.contains_key(*key));
    let insertions = additions.map(|(index, (key, value))| Change::Insert {
        parent: at.clone(),
        index,
        key: Some(key.clone()),
        value: value.clone(),
    });
    Some(updates.chain(removals).chain(insertions).collect())
}

fn array_changes(at: &Pointer, old: &[Value], new: &[Value]) -> Vec<Change> {
    let shorter = old.len().min(new.len());
    let same_start = old
        .iter()
        .zip(new)
        .take_while(|(old, new)| is_identical(old, new))
        .count();
    let same_end = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(shorter - same_start)
        .take_while(|(old, new)| is_identical(old, new))
        .count();
    let old_middle = same_start..old.len() - same_end;
    let new_middle = same_start..new.len() - same_end;
    let kept = kept_items(&old[old_middle.clone()], &new[new_middle.clone()]);
    let kept = kept.into_iter().map(|(old, new)| (same_start + old, same_start + new));

    let mut updates = Vec::new();
    let mut removals = Vec::new();
    let mut insertions = Vec::new();
    let (mut old_start, mut new_start) = (same_start, same_start);
    for (old_end, new_end) in kept.chain([(old_middle.end, new_middle.end)]) {
        let paired = (old_end - old_start).min(new_end - new_start);
        for offset in 0..paired {
            let index = old_start + offset;
            updates.extend(item_changes(&at.child(index), &old[index], &new[new_start + offset]));
        }
        removals.extend((old_start + paired..old_end).map(|index| Change::Remove { at: at.child(index) }));
        insertions.extend((new_start + paired..new_end).map(|index| Change::Insert {
            parent: at.clone(),
            index,
            key: None,
            value: new[index].clone(),
        }));
        (old_start, new_start) = (old_end + 1, new_end + 1);
    }
    updates
        .into_iter()
        .chain(removals.into_iter().rev())
        .chain(insertions)
        .collect()
}

fn kept_items(old: &[Value], new: &[Value]) -> Vec<(usize, usize)> {
    if old.is_empty() || new.is_empty() || old.len().saturating_mul(new.len()) > MAX_COMPARISONS {
        return Vec::new();
    }
    let kept = longest_shared_run(old, new);
    let is_moved = |(index, item): (usize, &Value)| {
        let is_kept = kept.iter().any(|(old, _)| *old == index);
        !is_kept && new.iter().any(|other| is_identical(item, other))
    };
    if old.iter().enumerate().any(is_moved) {
        return Vec::new();
    }
    kept
}

fn longest_shared_run(old: &[Value], new: &[Value]) -> Vec<(usize, usize)> {
    let width = new.len() + 1;
    let mut lengths = vec![0_u32; (old.len() + 1) * width];
    for (row, old) in old.iter().enumerate().rev() {
        for (column, new) in new.iter().enumerate().rev() {
            lengths[row * width + column] = if is_identical(old, new) {
                lengths[(row + 1) * width + column + 1] + 1
            } else {
                lengths[(row + 1) * width + column].max(lengths[row * width + column + 1])
            };
        }
    }
    let mut shared = Vec::new();
    let (mut row, mut column) = (0, 0);
    while row < old.len() && column < new.len() {
        if is_identical(&old[row], &new[column]) {
            shared.push((row, column));
            (row, column) = (row + 1, column + 1);
        } else if lengths[(row + 1) * width + column] >= lengths[row * width + column + 1] {
            row += 1;
        } else {
            column += 1;
        }
    }
    shared
}

fn item_changes(at: &Pointer, old: &Value, new: &Value) -> Vec<Change> {
    let describes_same_thing = ["name", "in", "$ref", "url"]
        .iter()
        .all(|key| old.get(key) == new.get(key));
    if describes_same_thing {
        changes_between(at, old, new)
    } else {
        vec![replacement(at, new)]
    }
}

pub(super) fn is_identical(left: &Value, right: &Value) -> bool {
    match (left, right) {
        (Value::Object(left), Value::Object(right)) => {
            left.len() == right.len()
                && left
                    .iter()
                    .zip(right)
                    .all(|((left_key, left), (right_key, right))| left_key == right_key && is_identical(left, right))
        }
        (Value::Array(left), Value::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| is_identical(left, right))
        }
        _ => left == right,
    }
}
