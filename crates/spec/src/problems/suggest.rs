use std::collections::HashMap;

const MAX_NAME_LENGTH: usize = 128;
const MAX_DISTANCE: usize = 4;

pub(super) struct Suggestions<'a> {
    candidates: Vec<Candidate<'a>>,
    remembered: HashMap<String, Option<&'a str>>,
}

struct Candidate<'a> {
    name: &'a str,
    folded: Folded,
}

struct Folded {
    characters: Vec<char>,
    present: u64,
}

impl Folded {
    fn new(name: &str) -> Self {
        let characters: Vec<_> = name.to_lowercase().chars().collect();
        let present = characters
            .iter()
            .fold(0, |present, character| present | 1 << (*character as u32 % u64::BITS));
        Self { characters, present }
    }

    fn may_be_within(&self, limit: usize, other: &Self) -> bool {
        let only_in = |left: u64, right: u64| (left & !right).count_ones() as usize;
        self.characters.len().abs_diff(other.characters.len()) <= limit
            && only_in(self.present, other.present) <= limit
            && only_in(other.present, self.present) <= limit
    }
}

impl<'a> Suggestions<'a> {
    pub fn new(names: impl Iterator<Item = &'a str>) -> Self {
        let candidates = names
            .filter(|name| name.len() <= MAX_NAME_LENGTH)
            .map(|name| Candidate {
                name,
                folded: Folded::new(name),
            });
        Self {
            candidates: candidates.collect(),
            remembered: HashMap::new(),
        }
    }

    pub fn closest(&mut self, name: &str) -> Option<&'a str> {
        if let Some(known) = self.remembered.get(name) {
            return *known;
        }
        let found = self.search(name);
        self.remembered.insert(name.to_owned(), found);
        found
    }

    fn search(&self, name: &str) -> Option<&'a str> {
        if name.len() > MAX_NAME_LENGTH {
            return None;
        }
        let wanted = Folded::new(name);
        let mut limit = (name.chars().count() / 3).clamp(1, MAX_DISTANCE);
        let mut best = None;
        for candidate in &self.candidates {
            if !wanted.may_be_within(limit, &candidate.folded) {
                continue;
            }
            let Some(distance) = distance_within(limit, &wanted.characters, &candidate.folded.characters) else {
                continue;
            };
            best = Some(candidate.name);
            if distance == 0 {
                break;
            }
            limit = distance - 1;
        }
        best
    }
}

fn distance_within(limit: usize, left: &[char], right: &[char]) -> Option<usize> {
    let (left, right) = without_shared_ends(left, right);
    let too_far = limit + 1;
    let mut nearby = [too_far; 2 * MAX_DISTANCE + 2];
    for (shift, distance) in nearby[limit..=2 * limit].iter_mut().enumerate() {
        *distance = shift;
    }
    for (row, left_character) in left.iter().enumerate() {
        let mut added = too_far;
        let mut nearest = too_far;
        for shift in 0..=2 * limit {
            let column = row + 1 + shift;
            let right_character = column.checked_sub(limit + 1).and_then(|column| right.get(column));
            let replaced = nearby[shift] + usize::from(right_character != Some(left_character));
            let is_left_edge = column == limit;
            let distance = match right_character {
                Some(_) => replaced.min(added).min(nearby[shift + 1] + 1).min(too_far),
                None if is_left_edge => (row + 1).min(too_far),
                None => too_far,
            };
            nearby[shift] = distance;
            added = distance + 1;
            nearest = nearest.min(distance);
        }
        if nearest > limit {
            return None;
        }
    }
    let last = (right.len() + limit).checked_sub(left.len())?;
    nearby.get(last).copied().filter(|distance| *distance <= limit)
}

fn without_shared_ends<'a>(left: &'a [char], right: &'a [char]) -> (&'a [char], &'a [char]) {
    let is_same = |(left, right): &(&char, &char)| left == right;
    let start = left.iter().zip(right).take_while(is_same).count();
    let (left, right) = (&left[start..], &right[start..]);
    let end = left.iter().rev().zip(right.iter().rev()).take_while(is_same).count();
    (&left[..left.len() - end], &right[..right.len() - end])
}

#[cfg(test)]
#[path = "../../tests/problems/suggest.rs"]
mod tests;
