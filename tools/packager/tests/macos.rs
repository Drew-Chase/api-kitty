use super::*;

#[test]
fn the_bundle_holds_the_program_icon_licenses_and_plist() {
    let repository = Project::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    let folder = tempfile::tempdir().unwrap();
    let binary = folder.path().join(BINARY);
    fs::write(&binary, "binary").unwrap();

    let bundle = write_bundle(&repository, &binary, folder.path()).unwrap();

    for path in [
        "MacOS/api-kitten",
        "Resources/AppIcon.icns",
        "Resources/Licenses/LICENSE",
        "Info.plist",
    ] {
        assert!(bundle.join("Contents").join(path).is_file(), "{path}");
    }
}

#[test]
fn the_plist_names_the_program_and_version() {
    let plist = info_plist("1.2.3");
    assert!(plist.contains("<string>api-kitten</string>"));
    assert!(plist.contains("<string>1.2.3</string>"));
}
