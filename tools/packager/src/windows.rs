use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::Result;

use crate::archive::{self, Entry};
use crate::artifact::Arch;
use crate::project::{BINARY, Project};
use crate::{files, icons};

pub fn stage(project: &Project, binary: &Path) -> Result<PathBuf> {
    let directory = project.staging("windows");
    files::empty_directory(&directory)?;
    files::copy(binary, &directory.join(format!("{BINARY}.exe")))?;
    files::copy_into(&project.licenses(), &directory)?;
    icons::write_ico(&project.icon_source(), &directory.join(format!("{BINARY}.ico")))?;
    Ok(directory)
}

pub fn portable(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    let staged = stage(project, binary)?;
    let program = staged.join(format!("{BINARY}.exe"));
    let licenses = project.licenses();
    let mut entries = vec![Entry::program(&program)];
    entries.extend(licenses.iter().map(|license| Entry::file(license)));
    archive::zip(out, &format!("{BINARY}-v{}", project.version), &entries)
}

pub fn nsis(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    let staged = stage(project, binary)?;
    files::run(
        Command::new(makensis())
            .arg(define("APP_VERSION", &project.version))
            .arg(define("APP_VERSION_NUMERIC", project.numeric_version()))
            .arg(define("SOURCE_DIR", staged))
            .arg(define("OUT_FILE", out))
            .arg(project.packaging("windows/installer.nsi")),
    )
}

pub fn msi(project: &Project, binary: &Path, arch: Arch, out: &Path) -> Result<()> {
    let staged = stage(project, binary)?;
    let mut source = OsString::from("SourceDir=");
    source.push(staged);
    files::run(
        Command::new("wix")
            .args(["build", "-arch", arch.wix_name(), "-pdbtype", "none", "-d"])
            .arg(format!("Version={}", project.numeric_version()))
            .arg("-d")
            .arg(source)
            .arg("-out")
            .arg(out)
            .arg(project.packaging("windows/installer.wxs")),
    )
}

fn define(name: &str, value: impl Into<OsString>) -> OsString {
    let flag = if cfg!(windows) { "/D" } else { "-D" };
    let mut argument = OsString::from(format!("{flag}{name}="));
    argument.push(value.into());
    argument
}

fn makensis() -> PathBuf {
    let installed = env::var_os("ProgramFiles(x86)").map(|folder| PathBuf::from(folder).join("NSIS/makensis.exe"));
    installed
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("makensis"))
}
