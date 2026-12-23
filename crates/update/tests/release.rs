use super::*;

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

fn releases(versions: &[&str]) -> Releases {
    let release = |text: &&str| Release {
        version: version(text),
        published_at: None,
        notes: String::new(),
        page: None,
        assets: Vec::new(),
    };
    Releases::new(versions.iter().map(release).collect())
}

fn offered(versions: &[&str], current: &str) -> Option<String> {
    let releases = releases(versions);
    releases
        .update_for(&version(current))
        .map(|release| release.version.to_string())
}

#[test]
fn releases_are_listed_newest_first_and_once() {
    let releases = releases(&["0.2.0", "0.10.0", "0.9.0", "0.2.0", "0.10.0-beta.1"]);
    let order: Vec<String> = releases
        .all()
        .iter()
        .map(|release| release.version.to_string())
        .collect();
    assert_eq!(order, ["0.10.0", "0.10.0-beta.1", "0.9.0", "0.2.0"]);
}

#[test]
fn only_a_newer_version_is_an_update() {
    assert_eq!(offered(&["0.1.0", "0.2.0"], "0.1.0").as_deref(), Some("0.2.0"));
    assert_eq!(offered(&["0.1.0", "0.2.0"], "0.2.0"), None);
    assert_eq!(offered(&["0.1.0"], "0.2.0"), None);
    assert_eq!(offered(&[], "0.2.0"), None);
}

#[test]
fn previews_are_offered_only_to_previews() {
    let versions = ["0.1.0", "0.2.0-beta.2"];
    assert_eq!(offered(&versions, "0.1.0"), None);
    assert_eq!(offered(&versions, "0.2.0-beta.1").as_deref(), Some("0.2.0-beta.2"));
    assert_eq!(
        offered(&["0.2.0", "0.2.0-beta.2"], "0.2.0-beta.2").as_deref(),
        Some("0.2.0")
    );
}

#[test]
fn an_unreleased_version_sits_beside_the_one_before_it() {
    let releases = releases(&["0.3.0", "0.2.0", "0.1.0"]);
    assert_eq!(releases.position_of(&version("0.2.0")), Some(1));
    assert_eq!(releases.position_of(&version("0.2.5")), Some(1));
    assert_eq!(releases.position_of(&version("0.0.1")), Some(2));
    assert_eq!(Releases::default().position_of(&version("0.1.0")), None);
}
