use super::*;

fn chosen(installers: &[Installer], programs: &[&str]) -> Option<&'static str> {
    let folder = tempfile::tempdir().unwrap();
    for program in programs {
        std::fs::write(folder.path().join(program), "").unwrap();
    }
    choose(installers, &folder.path().as_os_str().to_owned()).map(|(program, _)| program)
}

#[test]
fn the_tool_that_brings_in_new_dependencies_comes_first() {
    assert_eq!(chosen(&DEB_INSTALLERS, &["dpkg", "apt-get"]), Some("apt-get"));
    assert_eq!(chosen(&RPM_INSTALLERS, &["rpm", "zypper"]), Some("zypper"));
}

#[test]
fn the_plain_tool_is_the_fallback() {
    assert_eq!(chosen(&DEB_INSTALLERS, &["dpkg"]), Some("dpkg"));
    assert_eq!(chosen(&RPM_INSTALLERS, &["rpm"]), Some("rpm"));
    assert_eq!(chosen(&RPM_INSTALLERS, &[]), None);
}
