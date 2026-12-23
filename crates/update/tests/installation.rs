use super::*;
use std::fs;

fn on(system: System, program: &Path) -> Surroundings {
    Surroundings {
        system,
        program: program.to_owned(),
        app_image: None,
        app_image_mount: None,
        is_flatpak: false,
        owner: None,
        program_files: None,
    }
}

#[test]
fn an_unpacked_tarball_updates_in_place() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("api-kitten");
    assert_eq!(
        on(System::Linux, &program).installation(),
        Installation::Tarball(program)
    );
}

#[test]
fn a_build_made_by_cargo_never_updates() {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(".cargo-lock"), "").unwrap();
    let program = folder.path().join("api-kitten");
    assert_eq!(on(System::Linux, &program).installation(), Installation::Unmanaged);
}

#[test]
fn a_folder_that_can_not_be_written_never_updates() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("missing").join("api-kitten");
    assert_eq!(on(System::Linux, &program).installation(), Installation::Unmanaged);
}

#[test]
fn packages_belong_to_their_package_manager() {
    let program = PathBuf::from("/usr/bin/api-kitten");
    let owned = |owner| Surroundings {
        owner,
        ..on(System::Linux, &program)
    };
    assert_eq!(
        owned(Some(PackageOwner::Dpkg)).installation(),
        Installation::Deb(program.clone())
    );
    assert_eq!(
        owned(Some(PackageOwner::Rpm)).installation(),
        Installation::Rpm(program.clone())
    );
    assert_eq!(owned(None).installation(), Installation::Unmanaged);
}

#[test]
fn a_flatpak_is_left_to_flatpak() {
    let surroundings = Surroundings {
        is_flatpak: true,
        ..on(System::Linux, Path::new("/app/bin/api-kitten"))
    };
    assert_eq!(surroundings.installation(), Installation::Unmanaged);
}

#[test]
fn an_app_image_counts_only_when_the_program_runs_from_it() {
    let folder = tempfile::tempdir().unwrap();
    let image = folder.path().join("kitten.AppImage");
    let program = folder.path().join("api-kitten");
    let from = |mount: &Path| Surroundings {
        app_image: Some(image.clone()),
        app_image_mount: Some(mount.to_owned()),
        ..on(System::Linux, &program)
    };
    assert_eq!(
        from(folder.path()).installation(),
        Installation::AppImage(image.clone())
    );
    assert_eq!(
        from(Path::new("/tmp/.mount_terminal")).installation(),
        Installation::Tarball(program.clone())
    );
}

#[test]
fn a_mac_app_is_replaced_as_a_whole() {
    let folder = tempfile::tempdir().unwrap();
    let bundle = folder.path().join("API Kitten.app");
    let program = bundle.join("Contents/MacOS/api-kitten");
    assert_eq!(
        on(System::Macos, &program).installation(),
        Installation::MacBundle(bundle)
    );
    let loose = folder.path().join("api-kitten");
    assert_eq!(on(System::Macos, &loose).installation(), Installation::Unmanaged);
}

#[test]
fn windows_copies_are_told_apart() {
    let folder = tempfile::tempdir().unwrap();
    let program = folder.path().join("api-kitten.exe");
    let installed = || on(System::Windows, &program);
    assert_eq!(
        installed().installation(),
        Installation::WindowsPortable(program.clone())
    );
    let machine_wide = Surroundings {
        program_files: Some(folder.path().to_owned()),
        ..installed()
    };
    assert_eq!(machine_wide.installation(), Installation::WindowsMsi(program.clone()));
    fs::write(folder.path().join("uninstall.exe"), "").unwrap();
    assert_eq!(installed().installation(), Installation::WindowsSetup(program));
}

#[test]
fn downloads_are_named_as_the_packager_names_them() {
    let version = Version::parse("0.2.0-beta.1").unwrap();
    let name = |installation: Installation| installation.asset_name(&version).unwrap();
    let arch = env::consts::ARCH;
    assert_eq!(
        name(Installation::Deb(PathBuf::new())),
        format!("api-kitten-v0.2.0-beta.1-linux-{arch}.deb")
    );
    assert_eq!(
        name(Installation::WindowsSetup(PathBuf::new())),
        format!("api-kitten-v0.2.0-beta.1-windows-{arch}-setup.exe")
    );
    assert_eq!(Installation::Unmanaged.asset_name(&version), None);
}
