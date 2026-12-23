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

#[test]
fn the_install_script_holds_the_same_icon_and_desktop_file() {
    let project = repository();
    let script = fs::read_to_string(project.root.join("install.sh")).unwrap();
    let icon = fs::read_to_string(project.icon_source()).unwrap();
    assert!(script.contains(&format!("\n{}\nICON\n", icon.trim_end())));
    let desktop = fs::read_to_string(project.packaging(&format!("linux/{APP_ID}.desktop"))).unwrap();
    for line in desktop.lines().filter(|line| !line.starts_with("Exec=")) {
        assert!(script.contains(&format!("\n{line}\n")), "{line}");
    }
}

#[cfg(target_os = "linux")]
mod install_script {
    use std::process::Output;

    use tempfile::TempDir;

    use super::*;

    const FAKE_CURL: &str = "#!/bin/sh\n\
        while [ $# -gt 0 ]; do\n\
          case \"$1\" in --output) out=\"$2\"; shift ;; https://*) address=\"$1\" ;; esac\n\
          shift\n\
        done\n\
        cp \"$RELEASE/${address##*/}\" \"$out\"\n";

    struct Computer(TempDir);

    impl Computer {
        fn new() -> Self {
            let computer = Self(tempfile::tempdir().unwrap());
            for folder in ["home", "release", "tools", "build"] {
                fs::create_dir(computer.path(folder)).unwrap();
            }
            let curl = computer.path("tools/curl");
            fs::write(&curl, FAKE_CURL).unwrap();
            files::set_executable(&curl).unwrap();
            let release = computer.path("release");
            fs::write(release.join("latest"), "{\"tag_name\": \"v0.3.0\"}").unwrap();
            let binary = computer.path("build/api-kitten");
            fs::write(&binary, "#!/bin/sh\necho meow\n").unwrap();
            let mut project = repository();
            project.version = "0.3.0".to_owned();
            tarball(&project, &binary, &release.join(archive_name())).unwrap();
            crate::checksums::write(&release).unwrap();
            computer
        }

        fn path(&self, path: &str) -> PathBuf {
            self.0.path().join(path)
        }

        fn run(&self, options: &[&str]) -> Output {
            let tools = format!("{}:/usr/bin:/bin", self.path("tools").display());
            Command::new("sh")
                .arg(repository().root.join("install.sh"))
                .args(options)
                .env_clear()
                .env("HOME", self.path("home"))
                .env("PATH", tools)
                .env("RELEASE", self.path("release"))
                .output()
                .unwrap()
        }
    }

    fn archive_name() -> String {
        format!("api-kitten-v0.3.0-linux-{}.tar.gz", env::consts::ARCH)
    }

    #[test]
    fn it_downloads_installs_and_removes_the_newest_release() {
        let computer = Computer::new();
        let installed = computer.run(&[]);
        assert!(installed.status.success(), "{installed:?}");
        let command = computer.path("home/.local/bin/api-kitten");
        let output = Command::new(&command).output().unwrap();
        assert_eq!(output.stdout, b"meow\n");
        let desktop = computer.path(&format!("home/.local/share/applications/{APP_ID}.desktop"));
        let entry = fs::read_to_string(&desktop).unwrap();
        assert!(entry.contains(&format!("Exec=\"{}\"\n", command.display())));

        let settings = computer.path("home/.local/share/apikitten/settings.json");
        fs::create_dir_all(settings.parent().unwrap()).unwrap();
        fs::write(&settings, "{}").unwrap();
        assert!(computer.run(&["--uninstall"]).status.success());
        assert!(!command.exists() && !desktop.exists());
        assert!(!computer.path("home/.local/lib/api-kitten").exists());
        assert!(settings.exists());
    }

    #[test]
    fn a_damaged_download_installs_nothing() {
        let computer = Computer::new();
        fs::write(computer.path("release").join(archive_name()), "scratched").unwrap();
        let output = computer.run(&[]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("damaged"));
        assert!(!computer.path("home/.local").exists());
    }

    #[test]
    fn a_program_from_elsewhere_is_left_alone() {
        let computer = Computer::new();
        let command = computer.path("home/.local/bin/api-kitten");
        fs::create_dir_all(command.parent().unwrap()).unwrap();
        fs::write(&command, "mine").unwrap();
        assert!(!computer.run(&[]).status.success());
        assert_eq!(fs::read(&command).unwrap(), b"mine");
    }
}
