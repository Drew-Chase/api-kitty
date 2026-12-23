use std::collections::HashMap;

use crate::{Pointer, syntax::Collection};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Spot {
    Before(usize),
    After(usize),
}

#[derive(Default)]
pub(super) struct Orders(HashMap<Pointer, Order>);

impl Orders {
    pub fn of(&mut self, parent: &Pointer, collection: &Collection) -> &mut Order {
        self.0
            .entry(parent.clone())
            .or_insert_with(|| Order::new(collection.children.len()))
    }
}

pub(super) struct Order(Vec<Entry>);

#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Written(usize),
    Added,
}

impl Order {
    fn new(count: usize) -> Self {
        Self((0..count).map(Entry::Written).collect())
    }

    pub fn insert(&mut self, index: usize) -> Option<Spot> {
        let index = index.min(self.0.len());
        let written = |entry: &Entry| match entry {
            Entry::Written(index) => Some(*index),
            Entry::Added => None,
        };
        let before = self.0[..index].iter().rev().find_map(written).map(Spot::After);
        let spot = before.or_else(|| self.0[index..].iter().find_map(written).map(Spot::Before));
        self.0.insert(index, Entry::Added);
        spot
    }

    pub fn remove(&mut self, written: usize) {
        self.0.retain(|entry| *entry != Entry::Written(written));
    }
}

#[cfg(test)]
#[path = "../../tests/edit/order.rs"]
mod tests;
