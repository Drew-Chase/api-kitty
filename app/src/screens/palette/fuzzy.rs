const CONSECUTIVE_BONUS: i64 = 5;
const WORD_START_BONUS: i64 = 8;
const MATCH_POINTS: i64 = 1;
const MAX_GAP_PENALTY: i64 = 3;

pub fn score(query: &str, text: &str) -> Option<i64> {
    let text = fold(text);
    let mut position = 0;
    let mut previous: Option<usize> = None;
    let mut total = 0;
    for wanted in fold(query).into_iter().filter(|character| !character.is_whitespace()) {
        let found = (position..text.len()).find(|&index| text[index] == wanted)?;
        total += step_points(&text, position, found, previous);
        previous = Some(found);
        position = found + 1;
    }
    Some(total)
}

fn fold(text: &str) -> Vec<char> {
    text.to_lowercase().chars().collect()
}

fn step_points(text: &[char], position: usize, found: usize, previous: Option<usize>) -> i64 {
    let gap = i64::try_from(found - position).unwrap_or(i64::MAX);
    let mut points = MATCH_POINTS - gap.min(MAX_GAP_PENALTY);
    if previous.is_some_and(|previous| previous + 1 == found) {
        points += CONSECUTIVE_BONUS;
    }
    if found == 0 || !text[found - 1].is_alphanumeric() {
        points += WORD_START_BONUS;
    }
    points
}

#[cfg(test)]
#[path = "../../../tests/screens/palette/fuzzy.rs"]
mod tests;
