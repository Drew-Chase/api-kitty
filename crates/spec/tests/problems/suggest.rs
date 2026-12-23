use super::Suggestions;
use crate::random_edits::Random;

fn full_distance(left: &str, right: &str) -> usize {
    let right: Vec<_> = right.chars().collect();
    let mut previous: Vec<_> = (0..=right.len()).collect();
    for (row, left_character) in left.chars().enumerate() {
        let mut current = vec![row + 1];
        for (column, right_character) in right.iter().enumerate() {
            let replaced = previous[column] + usize::from(left_character != *right_character);
            current.push(replaced.min(current[column] + 1).min(previous[column + 1] + 1));
        }
        previous = current;
    }
    previous[right.len()]
}

fn nearest_of_all<'a>(name: &str, names: &[&'a str]) -> Option<&'a str> {
    let limit = (name.chars().count() / 3).clamp(1, 4);
    names
        .iter()
        .map(|candidate| {
            (
                full_distance(&name.to_lowercase(), &candidate.to_lowercase()),
                *candidate,
            )
        })
        .filter(|(distance, _)| *distance <= limit)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

fn random_name(random: &mut Random) -> String {
    let length = random.below(14);
    (0..length)
        .map(|_| *random.pick(&['a', 'b', 'C', 'c', 'é', 'İ']))
        .collect()
}

#[test]
fn small_mistakes_are_recognised() {
    let names = ["Cat", "Problem", "Visit", "VisitInput"];
    let mut suggestions = Suggestions::new(names.into_iter());
    let mut suggest = |name| suggestions.closest(name);
    assert_eq!(suggest("Problm"), Some("Problem"));
    assert_eq!(suggest("visit"), Some("Visit"));
    assert_eq!(suggest("VistInput"), Some("VisitInput"));
    assert_eq!(suggest("Treat"), None);
    assert_eq!(suggest(""), None);
    assert_eq!(suggest("Problm"), Some("Problem"));
}

#[test]
fn the_nearest_name_is_the_one_a_full_comparison_finds() {
    let mut random = Random(7);
    for _ in 0..300 {
        let names: Vec<_> = (0..12).map(|_| random_name(&mut random)).collect();
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut suggestions = Suggestions::new(names.iter().copied());
        for _ in 0..10 {
            let name = random_name(&mut random);
            assert_eq!(
                suggestions.closest(&name),
                nearest_of_all(&name, &names),
                "{name} in {names:?}"
            );
        }
    }
}

#[test]
fn very_long_names_are_left_alone() {
    let long = "a".repeat(129);
    let mut suggestions = Suggestions::new(["a", long.as_str()].into_iter());
    assert_eq!(suggestions.closest(&long), None);
    assert_eq!(suggestions.closest(&"a".repeat(128)), None);
}
