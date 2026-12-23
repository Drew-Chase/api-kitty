use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tempfile::TempDir;

use super::*;
use crate::support::{FakeGithub, FakeRelease, tarball, zipped};

const OLD: &[u8] = b"the old program";
const NEW: &[u8] = b"the new program";

struct Copy {
    _folder: TempDir,
    program: PathBuf,
}

impl Copy {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("api-kitten");
        fs::write(&program, OLD).unwrap();
        Self {
            _folder: folder,
            program,
        }
    }

    fn content(&self) -> Vec<u8> {
        fs::read(&self.program).unwrap()
    }
}

fn update(release: FakeRelease, installation: &Installation) -> Result<Finish, UpdateError> {
    let github = FakeGithub::start(vec![release]);
    let releases = github.source.fetch().unwrap();
    install(&github.source, &releases.all()[0], installation, |_| {})
}

fn asset(installation: &Installation) -> String {
    installation.asset_name(&"0.2.0".parse().unwrap()).unwrap()
}

fn archive() -> Vec<u8> {
    let name = format!("api-kitten-v0.2.0/api-kitten{}", std::env::consts::EXE_SUFFIX);
    tarball(&name, NEW)
}

#[test]
fn an_unpacked_program_is_replaced_and_restarted() {
    let copy = Copy::new();
    let installation = Installation::Tarball(copy.program.clone());
    let release = FakeRelease::new("0.2.0").file(asset(&installation), archive());
    let finish = update(release.with_checksums(), &installation).unwrap();
    assert_eq!(finish, Finish::Restart(copy.program.clone()));
    assert_eq!(copy.content(), NEW);
}

#[test]
fn progress_reaches_the_end() {
    let copy = Copy::new();
    let installation = Installation::Tarball(copy.program.clone());
    let release = FakeRelease::new("0.2.0").file(asset(&installation), archive());
    let github = FakeGithub::start(vec![release.with_checksums()]);
    let releases = github.source.fetch().unwrap();
    let shares = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&shares);
    install(&github.source, &releases.all()[0], &installation, move |share| {
        seen.lock().unwrap().push(share);
    })
    .unwrap();
    assert_eq!(shares.lock().unwrap().last(), Some(&1.));
}

#[test]
fn a_damaged_download_leaves_the_program_alone() {
    let copy = Copy::new();
    let installation = Installation::Tarball(copy.program.clone());
    let mut release = FakeRelease::new("0.2.0")
        .file(asset(&installation), archive())
        .with_checksums();
    release.files[0].1 = tarball("api-kitten-v0.2.0/api-kitten", b"something else");
    assert!(matches!(update(release, &installation), Err(UpdateError::Damaged)));
    assert_eq!(copy.content(), OLD);
}

#[test]
fn a_download_without_a_checksum_is_refused() {
    let copy = Copy::new();
    let installation = Installation::Tarball(copy.program.clone());
    let release = FakeRelease::new("0.2.0").file(asset(&installation), archive());
    assert!(matches!(update(release, &installation), Err(UpdateError::NoChecksum)));
    assert_eq!(copy.content(), OLD);
}

#[test]
fn a_release_without_this_download_is_refused() {
    let copy = Copy::new();
    let installation = Installation::Tarball(copy.program.clone());
    let release = FakeRelease::new("0.2.0").file("notes.txt", Vec::new());
    let result = update(release.with_checksums(), &installation);
    assert!(matches!(result, Err(UpdateError::NoDownload)));
}

#[test]
fn a_mac_app_loses_its_old_files() {
    let folder = tempfile::tempdir().unwrap();
    let bundle = folder.path().join("API Kitten.app");
    let program = bundle.join("Contents/MacOS/api-kitten");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, OLD).unwrap();
    fs::write(bundle.join("Contents/old.txt"), "old").unwrap();
    let installation = Installation::MacBundle(bundle.clone());
    let archive = zipped(&[
        ("API Kitten.app/Contents/MacOS/api-kitten", NEW),
        ("API Kitten.app/Contents/Info.plist", b"plist"),
    ]);
    let release = FakeRelease::new("0.2.0").file(asset(&installation), archive);
    let finish = update(release.with_checksums(), &installation).unwrap();
    assert_eq!(finish, Finish::Restart(bundle.clone()));
    assert_eq!(fs::read(&program).unwrap(), NEW);
    assert!(!bundle.join("Contents/old.txt").exists());
}

#[test]
fn a_windows_installer_is_kept_until_it_runs() {
    let installation = Installation::WindowsSetup(PathBuf::from("api-kitten.exe"));
    let release = FakeRelease::new("0.2.0").file(asset(&installation), NEW.to_vec());
    let Finish::RunSetup(installer) = update(release.with_checksums(), &installation).unwrap() else {
        panic!("the installer should run after the app closes");
    };
    assert_eq!(fs::read(&installer).unwrap(), NEW);
    fs::remove_dir_all(installer.parent().unwrap()).unwrap();
}

#[test]
fn an_unmanaged_copy_is_never_changed() {
    let release = FakeRelease::new("0.2.0").with_checksums();
    let result = update(release, &Installation::Unmanaged);
    assert!(matches!(result, Err(UpdateError::Unmanaged)));
}

#[cfg(unix)]
#[test]
fn an_app_image_stays_runnable() {
    use std::os::unix::fs::PermissionsExt;

    let copy = Copy::new();
    let image = copy.program.with_file_name("kitten.AppImage");
    fs::write(&image, OLD).unwrap();
    let installation = Installation::AppImage(image.clone());
    let release = FakeRelease::new("0.2.0").file(asset(&installation), NEW.to_vec());
    update(release.with_checksums(), &installation).unwrap();
    assert_eq!(fs::read(&image).unwrap(), NEW);
    assert_eq!(fs::metadata(&image).unwrap().permissions().mode() & 0o777, 0o755);
}
