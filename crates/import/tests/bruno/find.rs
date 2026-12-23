use super::*;
use crate::support::fixture;

#[test]
fn collections_come_from_workspaces_and_both_settings_files() {
    let folder = tempfile::tempdir().unwrap();
    let data = folder.path().join("bruno");
    let workspace = data.join("default-workspace");
    fs::create_dir_all(workspace.join("collections/inner")).unwrap();
    fs::write(workspace.join("collections/inner/bruno.json"), "{\"name\":\"Inner\"}").unwrap();
    let yaml = serde_json::to_string(&fixture("bruno-yaml")).unwrap();
    let bru = serde_json::to_string(&fixture("bruno-bru")).unwrap();
    let gone = serde_json::to_string(&folder.path().join("gone")).unwrap();
    fs::write(
        workspace.join("workspace.yml"),
        format!("collections:\n  - path: collections/inner\n  - path: {yaml}\n"),
    )
    .unwrap();
    fs::write(
        data.join("preferences.json"),
        format!("{{\"lastOpenedCollections\":[{yaml},{bru},{gone},\"relative\"]}}"),
    )
    .unwrap();
    fs::write(
        data.join("ui-state-snapshot.json"),
        format!("{{\"collections\":[{{\"pathname\":{bru}}},{{\"pathname\":{gone}}}]}}"),
    )
    .unwrap();

    let listing = find(&data);
    let names: Vec<&str> = listing
        .collections
        .iter()
        .map(|collection| collection.name.as_str())
        .collect();
    assert_eq!(names, ["Inner", "Litter Box", "Whisker Café"]);
    assert_eq!(listing.missing, 1);
    assert!(listing.collections[2].detail.ends_with("OpenCollection YAML"));
}

#[test]
fn damaged_settings_are_ignored() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("preferences.json"), "{").unwrap();
    fs::write(folder.path().join("ui-state-snapshot.json"), "[1]").unwrap();
    let listing = find(folder.path());
    assert!(listing.is_installed && listing.collections.is_empty());
}
