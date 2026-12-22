use std::collections::{HashMap, HashSet};

use kitten_spec::Operation;

use crate::state::{OperationKey, Outline};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Tag(String),
    Untagged,
    Schemas,
    Security,
}

impl Section {
    pub fn title(&self) -> &str {
        match self {
            Self::Tag(name) => name,
            Self::Untagged => "Untagged",
            Self::Schemas => "Schemas",
            Self::Security => "Security",
        }
    }

    fn starts_open(&self) -> bool {
        matches!(self, Self::Tag(_) | Self::Untagged)
    }
}

#[derive(Default)]
pub struct Folds {
    toggled: HashSet<Section>,
}

impl Folds {
    pub fn is_open(&self, section: &Section) -> bool {
        section.starts_open() != self.toggled.contains(section)
    }

    pub fn toggle(&mut self, section: &Section) {
        if !self.toggled.remove(section) {
            self.toggled.insert(section.clone());
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Item {
    Header {
        section: Section,
        count: usize,
        open: bool,
        follows_rows: bool,
    },
    Operation {
        index: usize,
        header: usize,
    },
    Schema {
        index: usize,
        header: usize,
    },
    Scheme {
        index: usize,
        header: usize,
    },
}

impl Item {
    pub fn header(&self) -> Option<usize> {
        match self {
            Self::Header { .. } => None,
            Self::Operation { header, .. } | Self::Schema { header, .. } | Self::Scheme { header, .. } => Some(*header),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spot {
    Header(Section),
    Operation(Section, OperationKey),
    Schema(String),
    Scheme(String),
}

pub fn spot_at(outline: &Outline, items: &[Item], position: usize) -> Option<Spot> {
    let item = items.get(position)?;
    Some(match item {
        Item::Header { section, .. } => Spot::Header(section.clone()),
        Item::Operation { index, header } => match items.get(*header)? {
            Item::Header { section, .. } => {
                Spot::Operation(section.clone(), OperationKey::of(outline.operations.get(*index)?))
            }
            _ => return None,
        },
        Item::Schema { index, .. } => Spot::Schema(outline.schemas.get(*index)?.name.clone()),
        Item::Scheme { index, .. } => Spot::Scheme(outline.security_schemes.get(*index)?.name.clone()),
    })
}

pub fn position_of(outline: &Outline, items: &[Item], spot: &Spot) -> Option<usize> {
    (0..items.len()).find(|position| spot_at(outline, items, *position).as_ref() == Some(spot))
}

pub fn position_of_operation(outline: &Outline, items: &[Item], key: &OperationKey) -> Option<usize> {
    items.iter().position(|item| match item {
        Item::Operation { index, .. } => outline
            .operations
            .get(*index)
            .is_some_and(|operation| operation.method == key.method && operation.path == key.path),
        _ => false,
    })
}

pub fn items(outline: &Outline, folds: &Folds, filter: &str) -> Vec<Item> {
    let terms: Vec<String> = filter.split_whitespace().map(str::to_lowercase).collect();
    let is_filtering = !terms.is_empty();
    let mut builder = Builder {
        items: Vec::new(),
        folds,
        is_filtering,
    };
    for (section, operations) in grouped(outline, &terms) {
        builder.section(section, operations.len(), |header| {
            let rows = operations.into_iter();
            rows.map(move |index| Item::Operation { index, header })
        });
    }
    if !is_filtering {
        let schemas = outline.schemas.len();
        builder.section(Section::Schemas, schemas, |header| {
            (0..schemas).map(move |index| Item::Schema { index, header })
        });
        let schemes = outline.security_schemes.len();
        builder.section(Section::Security, schemes, |header| {
            (0..schemes).map(move |index| Item::Scheme { index, header })
        });
    }
    builder.items
}

struct Builder<'a> {
    items: Vec<Item>,
    folds: &'a Folds,
    is_filtering: bool,
}

impl Builder<'_> {
    fn section<I: Iterator<Item = Item>>(&mut self, section: Section, count: usize, rows: impl FnOnce(usize) -> I) {
        if count == 0 {
            return;
        }
        let header = self.items.len();
        let open = self.is_filtering || self.folds.is_open(&section);
        let follows_rows = self.items.last().is_some_and(|item| item.header().is_some());
        self.items.push(Item::Header {
            section,
            count,
            open,
            follows_rows,
        });
        if open {
            self.items.extend(rows(header));
        }
    }
}

fn grouped(outline: &Outline, terms: &[String]) -> Vec<(Section, Vec<usize>)> {
    let mut tagged: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut untagged = Vec::new();
    let matching = outline.operations.iter().enumerate();
    for (index, operation) in matching.filter(|(_, operation)| matches(operation, terms)) {
        if operation.tags.is_empty() {
            untagged.push(index);
        }
        for tag in &operation.tags {
            let group = tagged.entry(tag).or_default();
            if group.last() != Some(&index) {
                group.push(index);
            }
        }
    }
    let in_order = outline.tags.iter().filter_map(|tag| {
        let operations = tagged.remove(tag.as_str())?;
        Some((Section::Tag(tag.clone()), operations))
    });
    let mut groups: Vec<_> = in_order.collect();
    if !untagged.is_empty() {
        groups.push((Section::Untagged, untagged));
    }
    groups
}

fn matches(operation: &Operation, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let method = operation.method.to_string();
    let fields = [
        Some(method.as_str()),
        Some(operation.path.as_str()),
        operation.summary.as_deref(),
        operation.operation_id.as_deref(),
    ];
    let fields: Vec<String> = fields.into_iter().flatten().map(str::to_lowercase).collect();
    terms.iter().all(|term| fields.iter().any(|field| field.contains(term)))
}

#[cfg(test)]
#[path = "../../../tests/screens/explorer/tree.rs"]
mod tests;
