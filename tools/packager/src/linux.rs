use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use crate::archive::{self, Entry};
use crate::artifact::Arch;
use crate::project::{APP_ID, BINARY, Project};
use crate::{files, icons};

const APP_RUN: &str = "#!/bin/sh\n\
    here=\"$(dirname \"$(readlink -f \"$0\")\")\"\n\
    exec \"$here/usr/bin/api-kitten\" \"$@\"\n";

pub fn tarball(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    let licenses = project.licenses();
    let mut entries = vec![Entry::program(binary)];
    entries.extend(licenses.iter().map(|license| Entry::file(license)));
    archive::tar_gz(out, &format!("{BINARY}-v{}", project.version), &entries)
}

pub fn stage_tree(project: &Project, binary: &Path) -> Result<PathBuf> {
    let tree = project.staging("linux");
    files::empty_directory(&tree)?;
    let share = tree.join("usr/share");
    files::copy_program(binary, &tree.join("usr/bin").join(BINARY))?;
    files::copy(
        &project.packaging(&format!("linux/{APP_ID}.desktop")),
        &share.join(format!("applications/{APP_ID}.desktop")),
    )?;
    files::copy(
        &project.packaging(&format!("linux/{APP_ID}.metainfo.xml")),
        &share.join(format!("metainfo/{APP_ID}.metainfo.xml")),
    )?;
    files::copy_into(&project.licenses(), &share.join("licenses").join(BINARY))?;
    icons::write_hicolor(&project.icon_source(), &share)?;
    Ok(tree)
}

pub fn deb(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    stage_tree(project, binary)?;
    files::run(
        Command::new("cargo")
            .current_dir(&project.root)
            .args(["deb", "--package", BINARY, "--no-build", "--no-strip", "--output"])
            .arg(out),
    )
}

pub fn rpm(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    stage_tree(project, binary)?;
    files::run(
        Command::new("cargo")
            .current_dir(&project.root)
            .args(["generate-rpm", "--package", "app", "--set-metadata"])
            .arg(format!("version=\"{}\"", project.linux_version()))
            .arg("--output")
            .arg(out),
    )
}

pub fn appimage(project: &Project, binary: &Path, arch: Arch, out: &Path) -> Result<()> {
    let tree = stage_tree(project, binary)?;
    let app_dir = project.staging("appimage/ApiKitten.AppDir");
    files::empty_directory(&app_dir)?;
    copy_tree(&tree, &app_dir)?;
    bundle_libraries(binary, &app_dir.join("usr/lib"))?;
    files::copy_into(
        &[project.packaging("licenses/libxkbcommon.txt")],
        &app_dir.join("usr/share/licenses").join(BINARY),
    )?;

    let desktop = format!("{APP_ID}.desktop");
    let icon = format!("{APP_ID}.png");
    files::copy(
        &tree.join("usr/share/applications").join(&desktop),
        &app_dir.join(&desktop),
    )?;
    let large_icon = tree.join("usr/share/icons/hicolor/256x256/apps").join(&icon);
    files::copy(&large_icon, &app_dir.join(&icon))?;
    files::copy(&large_icon, &app_dir.join(".DirIcon"))?;

    let app_run = app_dir.join("AppRun");
    fs::write(&app_run, APP_RUN).with_context(|| format!("could not write {}", app_run.display()))?;
    files::set_executable(&app_run)?;

    let tool = env::var_os("APPIMAGETOOL").unwrap_or_else(|| "appimagetool".into());
    let mut command = Command::new(tool);
    command
        .env("ARCH", arch.name())
        .env("VERSION", &project.version)
        .arg("--no-appstream");
    if let Some(runtime) = env::var_os("APPIMAGE_RUNTIME") {
        command.arg("--runtime-file").arg(runtime);
    }
    files::run(command.arg(&app_dir).arg(out))
}

pub fn flatpak(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    stage_tree(project, binary)?;
    let work = project.staging("flatpak");
    let repository = work.join("repo");
    files::empty_directory(&repository)?;
    files::run(
        Command::new("flatpak-builder")
            .args(["--force-clean", "--disable-rofiles-fuse"])
            .arg("--state-dir")
            .arg(work.join("state"))
            .arg("--repo")
            .arg(&repository)
            .arg(work.join("build"))
            .arg(project.packaging(&format!("linux/{APP_ID}.yml"))),
    )?;
    files::run(
        Command::new("flatpak")
            .arg("build-bundle")
            .arg("--runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo")
            .arg(&repository)
            .arg(out)
            .arg(APP_ID),
    )
}

const BUNDLED_LIBRARIES: [&str; 1] = ["libxkbcommon-x11.so.0"];

pub fn library_path(ldd_output: &str, name: &str) -> Option<PathBuf> {
    ldd_output.lines().find_map(|line| {
        let (library, location) = line.trim().split_once(" => ")?;
        let path = location.split(" (").next()?;
        (library == name).then(|| PathBuf::from(path))
    })
}

fn bundle_libraries(binary: &Path, directory: &Path) -> Result<()> {
    let output = Command::new("ldd")
        .arg(binary)
        .output()
        .context("could not start ldd")?;
    let listing = String::from_utf8_lossy(&output.stdout);
    for name in BUNDLED_LIBRARIES {
        if let Some(path) = library_path(&listing, name) {
            files::copy(&path, &directory.join(name))?;
        }
    }
    Ok(())
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    for entry in fs::read_dir(from).with_context(|| format!("could not read {}", from.display()))? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            files::copy(&entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/linux.rs"]
mod tests;
