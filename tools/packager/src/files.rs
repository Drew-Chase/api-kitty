use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

pub fn create_directory(path: &Path) -> Result<()> {
    fs::create_dir_all(path).with_context(|| format!("could not create {}", path.display()))
}

pub fn remove_directory(path: &Path) -> Result<()> {
    match fs::remove_dir_all(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => {
            Err(error).with_context(|| format!("could not remove {}", path.display()))
        }
        _ => Ok(()),
    }
}

pub fn empty_directory(path: &Path) -> Result<()> {
    remove_directory(path)?;
    create_directory(path)
}

pub fn copy(from: &Path, to: &Path) -> Result<()> {
    if let Some(parent) = to.parent() {
        create_directory(parent)?;
    }
    fs::copy(from, to).with_context(|| format!("could not copy {} to {}", from.display(), to.display()))?;
    Ok(())
}

pub fn copy_program(from: &Path, to: &Path) -> Result<()> {
    copy(from, to)?;
    set_executable(to)
}

pub fn copy_into(sources: &[impl AsRef<Path>], directory: &Path) -> Result<()> {
    for source in sources {
        let source = source.as_ref();
        let name = source
            .file_name()
            .with_context(|| format!("{} has no file name", source.display()))?;
        copy(source, &directory.join(name))?;
    }
    Ok(())
}

#[cfg(unix)]
pub fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        .with_context(|| format!("could not make {} executable", path.display()))
}

#[cfg(not(unix))]
pub fn set_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(unix)]
pub fn symlink(target: &str, link: &Path) -> Result<()> {
    std::os::unix::fs::symlink(target, link).with_context(|| format!("could not link {}", link.display()))
}

#[cfg(not(unix))]
pub fn symlink(_target: &str, link: &Path) -> Result<()> {
    anyhow::bail!(
        "{} needs a symbolic link, which this system's packages don't use",
        link.display()
    )
}

pub fn run(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command
        .status()
        .with_context(|| format!("could not start {program}. Is it installed?"))?;
    ensure!(status.success(), "{program} failed: {status}");
    Ok(())
}
