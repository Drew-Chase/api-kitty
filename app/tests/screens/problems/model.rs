use kitten_spec::Severity;

use super::{Counts, Show, matching, place};
use crate::support::{SPEC, at, spec};

#[test]
fn problems_are_counted_and_filtered() {
    let problems = spec(&SPEC.replace("schemas/Cat'", "schemas/Cot'")).problems();
    let counts = Counts::of(&problems);
    assert!(counts.errors > 0);
    assert_eq!(counts.errors + counts.warnings, problems.len());
    assert_eq!(matching(&problems, Show::All, "").len(), problems.len());
    let errors = matching(&problems, Show::Errors, "");
    assert!(errors.iter().all(|index| problems[*index].severity == Severity::Error));
    assert_eq!(matching(&problems, Show::All, "  COT ").len(), counts.errors);
    assert!(matching(&problems, Show::All, "nothing like this").is_empty());
}

#[test]
fn a_deep_place_is_shortened_from_the_front() {
    assert_eq!(place(&at("/info/title")), "info › title");
    assert_eq!(place(&at("/a/b/c/d/e/f")), "… › c › d › e › f");
}
