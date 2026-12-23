use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::artifact::System;

pub const BINARY: &str = "api-kitten";
pub const DISPLAY_NAME: &str = "API Kitten";
pub const APP_ID: &str = "io.github.drew_chase.ApiKitten";

pub struct Project {
    pub root: PathBuf,
    pub version: String,
}

impl Project {
    pub fn load(root: &Path) -> Result<Self> {
        let root = std::path::absolute(root)?;
        let manifest = root.join("app/Cargo.toml");
        let text = fs::read_to_string(&manifest).with_context(|| format!("could not read {}", manifest.display()))?;
        let version = read_version(&text).with_context(|| format!("no package version in {}", manifest.display()))?;
        Ok(Self { root, version })
    }

    pub fn numeric_version(&self) -> &str {
        self.version.split(['-', '+']).next().unwrap_or(&self.version)
    }

    pub fn linux_version(&self) -> String {
        self.version.replacen('-', "~", 1)
    }

    pub fn check_tag(&self, tag: &str) -> Result<()> {
        ensure!(
            tag == format!("v{}", self.version),
            "the tag {tag} does not match version {} in app/Cargo.toml",
            self.version
        );
        Ok(())
    }

    pub fn icon_source(&self) -> PathBuf {
        self.root.join(".design/assets/logo/app-icon.svg")
    }

    pub fn packaging(&self, path: &str) -> PathBuf {
        self.root.join("packaging").join(path)
    }

    pub fn staging(&self, path: &str) -> PathBuf {
        self.root.join("target/package").join(path)
    }

    pub fn third_party_licenses(&self) -> PathBuf {
        self.packaging("licenses/THIRD-PARTY-LICENSES.txt")
    }

    pub fn licenses(&self) -> [PathBuf; 4] {
        [
            "LICENSE",
            "packaging/licenses/THIRD-PARTY-LICENSES.txt",
            ".design/assets/fonts/JetBrainsMono-OFL.txt",
            ".design/assets/fonts/PixelifySans-OFL.txt",
        ]
        .map(|path| self.root.join(path))
    }

    pub fn release_binary(&self, system: System) -> PathBuf {
        let target = env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
        let suffix = if system == System::Windows { ".exe" } else { "" };
        self.root.join(target).join("release").join(format!("{BINARY}{suffix}"))
    }
}

fn read_version(manifest: &str) -> Option<String> {
    let table: toml::Table = manifest.parse().ok()?;
    Some(table.get("package")?.get("version")?.as_str()?.to_owned())
}

#[cfg(test)]
#[path = "../tests/project.rs"]
mod tests;
