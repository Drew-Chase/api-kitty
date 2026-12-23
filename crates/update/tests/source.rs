use super::*;
use crate::support::{FakeGithub, FakeRelease};

#[test]
fn releases_carry_their_notes_date_and_page() {
    let github = FakeGithub::start(vec![
        FakeRelease::new("0.1.0"),
        FakeRelease::new("0.2.0").file("one.txt", b"one".to_vec()),
    ]);
    let releases = github.source.fetch().unwrap();
    let newest = &releases.all()[0];
    assert_eq!(newest.version.to_string(), "0.2.0");
    assert_eq!(newest.notes, "Notes for 0.2.0");
    assert_eq!(newest.published_at, "2026-12-22T10:00:00Z".parse().ok());
    assert_eq!(
        newest.page.as_deref(),
        Some("https://github.com/cats/kitten/releases/tag/v0.2.0")
    );
    assert_eq!(newest.assets[0].name, "one.txt");
}

#[test]
fn tags_that_are_not_versions_are_left_out() {
    let github = FakeGithub::start(vec![FakeRelease::new("nightly"), FakeRelease::new("0.1.0")]);
    assert_eq!(github.source.fetch().unwrap().all().len(), 1);
}

#[test]
fn a_repository_that_can_not_be_seen_is_an_error() {
    let github = FakeGithub::start(Vec::new());
    let hidden = ReleaseSource::github("cats", "secret").at(github.source.api.clone());
    assert!(matches!(hidden.fetch(), Err(UpdateError::List(_))));
}
