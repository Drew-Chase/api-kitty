use std::collections::HashSet;

use super::*;
use crate::collection::Collection;

fn sample(body: &Body) -> (Sample, Findings) {
    let none = HashSet::new();
    let mut findings = Findings::default();
    let secrets = Secrets::gather(&Collection::default());
    let sample = of_request(body, None, &Scope::new(&none), &secrets, &mut findings);
    (sample.unwrap(), findings)
}

#[test]
fn a_large_or_broken_body_is_kept_without_an_example() {
    let (large, findings) = sample(&Body::Json(format!("[\"{}\"]", "x".repeat(LARGEST_EXAMPLE))));
    assert!(!large.keeps_example && large.value.is_some());
    assert_eq!(findings.problems.len(), 1);
    let (broken, findings) = sample(&Body::Json("{ \"password\": \"x\"".to_owned()));
    assert!(broken.value.is_none());
    assert_eq!(findings.problems.len(), 1);
}

#[test]
fn a_very_deep_body_is_not_kept() {
    let deep = format!("{}{}", "[".repeat(100), "]".repeat(100));
    assert!(sample(&Body::Json(deep)).0.value.is_none());
}

#[test]
fn media_types_are_checked() {
    assert_eq!(
        essence("Application/JSON; charset=utf-8").as_deref(),
        Some("application/json")
    );
    assert_eq!(essence("nonsense"), None);
    assert_eq!(essence("a/b/c"), None);
}
