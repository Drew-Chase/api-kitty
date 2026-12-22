use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};

use super::{Child, Collection, Kind, MAX_DEPTH, Node, Scalar, ScalarStyle, Shape, SyntaxError, scalar::resolve_plain};

const MAX_COPIED: usize = 1_000_000;

#[derive(Clone)]
struct Evaluated {
    value: Value,
    cost: usize,
    height: usize,
}

struct Evaluator {
    anchors: HashMap<usize, Evaluated>,
    aliased: HashSet<usize>,
    copied: usize,
}

pub(super) fn evaluate(root: &Node) -> Result<(Value, HashSet<usize>), SyntaxError> {
    let mut aliased = HashSet::new();
    collect_aliased(root, &mut aliased);
    let mut evaluator = Evaluator {
        anchors: HashMap::new(),
        aliased,
        copied: 0,
    };
    let evaluated = evaluator.node(root, 0)?;
    Ok((evaluated.value, evaluator.aliased))
}

impl Evaluator {
    fn node(&mut self, node: &Node, depth: usize) -> Result<Evaluated, SyntaxError> {
        let evaluated = match &node.kind {
            Kind::Scalar(scalar) => Evaluated::scalar(scalar),
            Kind::Alias(anchor) => self.alias(*anchor, node.start, depth)?,
            Kind::Collection(collection) if collection.shape == Shape::Mapping => self.mapping(collection, depth)?,
            Kind::Collection(collection) => self.sequence(collection, depth)?,
        };
        if let Some(anchor) = node.anchor.filter(|anchor| self.aliased.contains(anchor)) {
            self.charge(evaluated.cost, node.start)?;
            self.anchors.insert(anchor, evaluated.clone());
        }
        Ok(evaluated)
    }

    fn alias(&mut self, anchor: usize, offset: usize, depth: usize) -> Result<Evaluated, SyntaxError> {
        let target = self
            .anchors
            .get(&anchor)
            .ok_or_else(|| SyntaxError::new(offset, "This alias refers to a value that contains it."))?;
        if depth + target.height > MAX_DEPTH {
            return Err(SyntaxError::too_deep(offset));
        }
        let cost = target.cost;
        self.charge(cost, offset)?;
        Ok(self.anchors[&anchor].clone())
    }

    fn charge(&mut self, cost: usize, offset: usize) -> Result<(), SyntaxError> {
        self.copied = self.copied.saturating_add(cost);
        if self.copied > MAX_COPIED {
            return Err(SyntaxError::new(
                offset,
                "The aliases in this file expand to too much data.",
            ));
        }
        Ok(())
    }

    fn sequence(&mut self, collection: &Collection, depth: usize) -> Result<Evaluated, SyntaxError> {
        let mut items = Vec::with_capacity(collection.children.len());
        let mut size = Size::default();
        for child in &collection.children {
            let item = self.node(&child.node, depth + 1)?;
            size.include(&item);
            items.push(item.value);
        }
        Ok(size.finish(Value::Array(items)))
    }

    fn mapping(&mut self, collection: &Collection, depth: usize) -> Result<Evaluated, SyntaxError> {
        let mut entries = Map::new();
        let mut merged = Vec::new();
        let mut size = Size::default();
        for child in &collection.children {
            let evaluated = self.node(&child.node, depth + 1)?;
            size.include(&evaluated);
            if child.is_merge() {
                merged.push(evaluated.value);
            } else {
                insert_unique(&mut entries, child, evaluated.value)?;
            }
        }
        merged.into_iter().for_each(|source| merge(&mut entries, source));
        Ok(size.finish(Value::Object(entries)))
    }
}

impl Evaluated {
    fn scalar(scalar: &Scalar) -> Self {
        let is_text = scalar.forced_string || scalar.style != ScalarStyle::Plain;
        let value = if is_text {
            Value::String(scalar.text.clone())
        } else {
            resolve_plain(&scalar.text)
        };
        Self {
            value,
            cost: 1 + scalar.text.len(),
            height: 0,
        }
    }
}

#[derive(Default)]
struct Size {
    cost: usize,
    height: usize,
}

impl Size {
    fn include(&mut self, child: &Evaluated) {
        self.cost = self.cost.saturating_add(child.cost + 1);
        self.height = self.height.max(child.height);
    }

    fn finish(self, value: Value) -> Evaluated {
        Evaluated {
            value,
            cost: self.cost + 1,
            height: self.height + 1,
        }
    }
}

fn collect_aliased(node: &Node, aliased: &mut HashSet<usize>) {
    match &node.kind {
        Kind::Alias(anchor) => {
            aliased.insert(*anchor);
        }
        Kind::Collection(collection) => {
            let children = collection.children.iter();
            children.for_each(|child| collect_aliased(&child.node, aliased));
        }
        Kind::Scalar(_) => {}
    }
}

fn insert_unique(entries: &mut Map<String, Value>, child: &Child, value: Value) -> Result<(), SyntaxError> {
    let key = child.key_text().unwrap_or_default();
    if entries.contains_key(key) {
        return Err(SyntaxError::new(
            child.start,
            format!("The key \"{key}\" is already used in this object."),
        ));
    }
    entries.insert(key.to_owned(), value);
    Ok(())
}

fn merge(entries: &mut Map<String, Value>, source: Value) {
    match source {
        Value::Object(inherited) => {
            for (key, value) in inherited {
                entries.entry(key).or_insert(value);
            }
        }
        Value::Array(sources) => sources.into_iter().for_each(|source| merge(entries, source)),
        _ => {}
    }
}
