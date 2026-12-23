use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use crate::project::{BINARY, DISPLAY_NAME, Project};
use crate::{files, icons};

const BUNDLE_ID: &str = "io.github.drew-chase.ApiKitten";
const MINIMUM_SYSTEM: &str = "11.0";

pub fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>{DISPLAY_NAME}</string>
    <key>CFBundleDisplayName</key>
    <string>{DISPLAY_NAME}</string>
    <key>CFBundleIdentifier</key>
    <string>{BUNDLE_ID}</string>
    <key>CFBundleExecutable</key>
    <string>{BINARY}</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>LSMinimumSystemVersion</key>
    <string>{MINIMUM_SYSTEM}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright (c) 2026 Drew Chase. All rights reserved.</string>
</dict>
</plist>
"#
    )
}

pub fn write_bundle(project: &Project, binary: &Path, directory: &Path) -> Result<PathBuf> {
    let bundle = directory.join(format!("{DISPLAY_NAME}.app"));
    files::empty_directory(&bundle)?;
    let contents = bundle.join("Contents");
    let resources = contents.join("Resources");
    files::copy_program(binary, &contents.join("MacOS").join(BINARY))?;
    files::copy_into(&project.licenses(), &resources.join("Licenses"))?;
    icons::write_icns(&project.icon_source(), &resources.join("AppIcon.icns"))?;
    let plist = contents.join("Info.plist");
    fs::write(&plist, info_plist(project.numeric_version()))
        .with_context(|| format!("could not write {}", plist.display()))?;
    Ok(bundle)
}

fn signed_bundle(project: &Project, binary: &Path, directory: &Path) -> Result<PathBuf> {
    let bundle = write_bundle(project, binary, directory)?;
    files::run(
        Command::new("codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(&bundle),
    )?;
    Ok(bundle)
}

pub fn portable(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    let bundle = signed_bundle(project, binary, &project.staging("macos"))?;
    files::run(
        Command::new("ditto")
            .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
            .arg(bundle)
            .arg(out),
    )
}

pub fn dmg(project: &Project, binary: &Path, out: &Path) -> Result<()> {
    let image_root = project.staging("dmg");
    files::empty_directory(&image_root)?;
    signed_bundle(project, binary, &image_root)?;
    files::symlink("/Applications", &image_root.join("Applications"))?;
    files::run(
        Command::new("hdiutil")
            .args([
                "create",
                "-volname",
                DISPLAY_NAME,
                "-ov",
                "-format",
                "UDZO",
                "-srcfolder",
            ])
            .arg(&image_root)
            .arg(out),
    )
}

#[cfg(test)]
#[path = "../tests/macos.rs"]
mod tests;
