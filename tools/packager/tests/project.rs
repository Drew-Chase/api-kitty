use super::*;

fn project(version: &str) -> Project {
    Project {
        root: PathBuf::from("/repo"),
        version: version.to_owned(),
    }
}

#[test]
fn reads_the_package_version_and_not_a_dependency_version() {
    let manifest = "[dependencies]\nserde = { version = \"1\" }\n[package]\nversion = \"2.3.4\"\n";
    assert_eq!(read_version(manifest).as_deref(), Some("2.3.4"));
}

#[test]
fn a_prerelease_keeps_its_numbers_for_installers_and_sorts_before_the_release_on_linux() {
    let project = project("1.2.0-beta.1");
    assert_eq!(project.numeric_version(), "1.2.0");
    assert_eq!(project.linux_version(), "1.2.0~beta.1");
}

#[test]
fn accepts_only_the_matching_tag() {
    let project = project("0.1.0");
    assert!(project.check_tag("v0.1.0").is_ok());
    assert!(project.check_tag("v0.1.1").is_err());
    assert!(project.check_tag("0.1.0").is_err());
}

#[test]
fn loads_this_repository() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = Project::load(&root).unwrap();
    assert!(project.icon_source().is_file());
    assert!(project.licenses().iter().all(|license| license.is_file()));
}
