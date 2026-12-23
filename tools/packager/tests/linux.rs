use super::*;

fn repository() -> Project {
    Project::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn the_desktop_and_metainfo_files_agree_with_the_app_id() {
    let project = repository();
    let desktop = fs::read_to_string(project.packaging(&format!("linux/{APP_ID}.desktop"))).unwrap();
    let metainfo = fs::read_to_string(project.packaging(&format!("linux/{APP_ID}.metainfo.xml"))).unwrap();
    assert!(desktop.contains(&format!("Icon={APP_ID}\n")));
    assert!(desktop.contains(&format!("Exec={BINARY}\n")));
    assert!(metainfo.contains(&format!("<id>{APP_ID}</id>")));
    assert!(metainfo.contains("<project_license>LicenseRef-proprietary="));
}

#[test]
fn the_tarball_carries_the_program_and_every_license() {
    let folder = tempfile::tempdir().unwrap();
    let binary = folder.path().join(BINARY);
    fs::write(&binary, "binary").unwrap();
    let out = folder.path().join("out.tar.gz");

    tarball(&repository(), &binary, &out).unwrap();

    let file = fs::File::open(out).unwrap();
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(file));
    let entries = archive
        .entries()
        .unwrap()
        .map(|entry| entry.unwrap().path().unwrap().into_owned());
    let mut names: Vec<_> = entries.map(|path| path.file_name().unwrap().to_owned()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "JetBrainsMono-OFL.txt",
            "LICENSE",
            "PixelifySans-OFL.txt",
            "THIRD-PARTY-LICENSES.txt",
            BINARY
        ]
    );
}

#[test]
fn finds_a_library_in_the_ldd_listing() {
    let listing = "\tlinux-vdso.so.1 (0x1)\n\tlibxkbcommon-x11.so.0 => /usr/lib/libxkbcommon-x11.so.0 (0x2)\n";
    assert_eq!(
        library_path(listing, "libxkbcommon-x11.so.0"),
        Some(PathBuf::from("/usr/lib/libxkbcommon-x11.so.0"))
    );
    assert_eq!(library_path(listing, "libxcb.so.1"), None);
}
