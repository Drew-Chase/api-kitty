use super::*;

fn library(name: &str, version: &str, folder: &Path) -> Library {
    Library {
        name: name.to_owned(),
        version: version.to_owned(),
        manifest_path: folder.join("Cargo.toml"),
    }
}

#[test]
fn notices_are_told_from_other_files() {
    for name in [
        "NOTICE",
        "NOTICES.md",
        "COPYRIGHT",
        "LICENSE-THIRD-PARTY",
        "ThirdPartyNotices.txt",
        "LICENSE-LUCIDE",
    ] {
        assert!(is_notice(name), "{name}");
    }
    for name in ["LICENSE-MIT", "README.md", "lucide.json", "noticeboard.rs"] {
        assert!(!is_notice(name), "{name}");
    }
}

#[test]
fn only_included_libraries_add_their_notices() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("NOTICE"), "Made by cats  \r\n").unwrap();
    let libraries = [
        library("whisker", "1.0.0", folder.path()),
        library("whisker", "1.0.0-beta", folder.path()),
        library("claw", "2.0.0", folder.path()),
    ];
    let notices = extra_notices("- whisker 1.0.0 (https://example.com)\n", &libraries).unwrap();
    assert!(notices.contains("- whisker 1.0.0\n"));
    assert!(notices.ends_with("\n\nMade by cats\n"));
    assert!(!notices.contains("claw") && !notices.contains("beta"));
}

#[test]
fn libraries_with_the_same_notice_share_it() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("COPYRIGHT"), "Cats").unwrap();
    let libraries = [
        library("a", "1.0.0", folder.path()),
        library("b", "1.0.0", folder.path()),
    ];
    let notices = extra_notices("- a 1.0.0\n- b 1.0.0\n", &libraries).unwrap();
    assert_eq!(notices.matches("Cats").count(), 1);
    assert!(notices.contains("- a 1.0.0\n- b 1.0.0\n"));
}
