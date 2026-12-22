use super::fuzzy::score;
use super::items::{Group, Item};

const GROUPS: [Group; 3] = [Group::Endpoints, Group::Schemas, Group::Commands];

pub struct Section {
    pub group: Group,
    pub hits: Vec<usize>,
}

pub fn search(query: &str, items: &[Item]) -> Vec<Section> {
    GROUPS
        .into_iter()
        .filter_map(|group| section(group, query, items))
        .collect()
}

fn section(group: Group, query: &str, items: &[Item]) -> Option<Section> {
    let mut scored: Vec<(i64, usize, usize)> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| item.group == group)
        .filter_map(|(index, item)| Some((score(query, &item.search)?, item.search.len(), index)))
        .collect();
    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then(left.1.cmp(&right.1))
            .then(left.2.cmp(&right.2))
    });
    let hits: Vec<usize> = scored
        .into_iter()
        .take(limit(group))
        .map(|(_, _, index)| index)
        .collect();
    (!hits.is_empty()).then_some(Section { group, hits })
}

pub fn child_index(sections: &[Section], position: usize) -> usize {
    let mut child = 0;
    let mut seen = 0;
    for section in sections {
        child += 1;
        for _ in &section.hits {
            if seen == position {
                return child;
            }
            seen += 1;
            child += 1;
        }
    }
    child
}

fn limit(group: Group) -> usize {
    match group {
        Group::Endpoints => 30,
        Group::Schemas | Group::Commands => 10,
    }
}

#[cfg(test)]
#[path = "../../../tests/screens/palette/search.rs"]
mod tests;
