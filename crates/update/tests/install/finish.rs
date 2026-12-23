use super::*;

#[test]
fn only_a_restart_means_the_update_is_in_place() {
    assert!(Finish::Restart(PathBuf::new()).is_installed());
    assert!(!Finish::RunSetup(PathBuf::new()).is_installed());
}

#[test]
fn the_setup_program_is_told_it_is_updating() {
    let command = Finish::RunSetup(PathBuf::from("setup.exe")).command(1);
    assert_eq!(command.get_program(), "setup.exe");
    assert_eq!(command.get_args().collect::<Vec<_>>(), ["/UPDATE"]);
}

#[test]
fn paths_reach_the_msi_script_without_being_part_of_it() {
    let installer = PathBuf::from("it's; $(odd).msi");
    let finish = Finish::RunMsi {
        installer: installer.clone(),
        program: PathBuf::from("api-kitten.exe"),
    };
    let command = finish.command(7);
    assert!(command.get_args().all(|argument| argument != installer.as_os_str()));
    let given = |name: &str| {
        let mut values = command.get_envs();
        values.find(|(key, _)| *key == name).and_then(|(_, value)| value)
    };
    assert_eq!(given("KITTEN_INSTALLER"), Some(installer.as_os_str()));
    assert_eq!(given("KITTEN_PROCESS"), Some("7".as_ref()));
}

#[cfg(target_os = "linux")]
#[test]
fn the_new_program_starts_only_after_the_old_one_ends() {
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};

    let folder = tempfile::tempdir().unwrap();
    let (program, mark) = (folder.path().join("api kitten"), folder.path().join("started"));
    std::fs::write(&program, format!("#!/bin/sh\n: > '{}'\n", mark.display())).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut old = Command::new("sleep").arg("0.6").spawn().unwrap();
    let mut restart = Finish::Restart(program).command(old.id()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(250));
    assert!(!mark.exists());
    old.wait().unwrap();
    let asked = Instant::now();
    restart.wait().unwrap();
    assert!(mark.exists() && asked.elapsed() < Duration::from_secs(5));
}
