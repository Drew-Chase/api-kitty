use std::ffi::OsString;
use std::path::Path;
use std::process::{Command, Stdio};

use super::download::Downloaded;
use crate::UpdateError;

const ASKING_FOR_PERMISSION: &str = "pkexec";
const REFUSED: [i32; 2] = [126, 127];

type Installer = (&'static str, &'static [&'static str]);

const DEB_INSTALLERS: [Installer; 2] = [("apt-get", &["install", "--yes"]), ("dpkg", &["--install"])];
const RPM_INSTALLERS: [Installer; 3] = [
    ("dnf", &["install", "--assumeyes"]),
    ("zypper", &["--non-interactive", "install", "--allow-unsigned-rpm"]),
    ("rpm", &["--upgrade"]),
];

pub fn install_deb(package: &Downloaded) -> Result<(), UpdateError> {
    install_with(&DEB_INSTALLERS, &package.path)
}

pub fn install_rpm(package: &Downloaded) -> Result<(), UpdateError> {
    install_with(&RPM_INSTALLERS, &package.path)
}

fn install_with(installers: &[Installer], package: &Path) -> Result<(), UpdateError> {
    let search = std::env::var_os("PATH").unwrap_or_default();
    let (program, options) = choose(installers, &search).ok_or(UpdateError::Unmanaged)?;
    let status = Command::new(ASKING_FOR_PERMISSION)
        .arg(program)
        .args(options)
        .arg(package)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status()
        .map_err(|source| UpdateError::Start {
            program: ASKING_FOR_PERMISSION.to_owned(),
            source,
        })?;
    match status.code() {
        Some(0) => Ok(()),
        Some(code) if REFUSED.contains(&code) => Err(UpdateError::NotAllowed),
        _ => Err(UpdateError::Installer { program }),
    }
}

fn choose(installers: &[Installer], search: &OsString) -> Option<Installer> {
    let exists = |program: &str| std::env::split_paths(search).any(|folder| folder.join(program).is_file());
    installers.iter().copied().find(|(program, _)| exists(program))
}

#[cfg(test)]
#[path = "../../tests/install/package.rs"]
mod tests;
