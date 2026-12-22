const MAX_NAME_LENGTH: usize = 128;

pub(super) fn closest<'a>(name: &str, candidates: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let limit = (name.chars().count() / 3).clamp(1, 4);
    candidates
        .filter(|candidate| candidate.len() <= MAX_NAME_LENGTH && name.len() <= MAX_NAME_LENGTH)
        .map(|candidate| (distance(&name.to_lowercase(), &candidate.to_lowercase()), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

fn distance(left: &str, right: &str) -> usize {
    let right: Vec<_> = right.chars().collect();
    let mut previous: Vec<_> = (0..=right.len()).collect();
    for (row, left_character) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right_character) in right.iter().enumerate() {
            let replaced = previous[column] + usize::from(left_character != *right_character);
            let added = current[column] + 1;
            let removed = previous[column + 1] + 1;
            current.push(replaced.min(added).min(removed));
        }
        previous = current;
    }
    previous[right.len()]
}

#[cfg(test)]
#[path = "../../tests/problems/suggest.rs"]
mod tests;
