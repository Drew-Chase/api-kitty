use anyhow::{Result, bail};
use clap::ValueEnum;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Linux,
    Macos,
    Windows,
}

impl System {
    pub fn name(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Macos => "macos",
            Self::Windows => "windows",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    X86_64,
    Aarch64,
}

impl Arch {
    pub fn name(self) -> &'static str {
        match self {
            Self::X86_64 => "x86_64",
            Self::Aarch64 => "aarch64",
        }
    }

    pub fn wix_name(self) -> &'static str {
        match self {
            Self::X86_64 => "x64",
            Self::Aarch64 => "arm64",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub system: System,
    pub arch: Arch,
}

impl Platform {
    pub fn host() -> Result<Self> {
        let system = match std::env::consts::OS {
            "linux" => System::Linux,
            "macos" => System::Macos,
            "windows" => System::Windows,
            other => bail!("packaging for {other} is not supported"),
        };
        let arch = match std::env::consts::ARCH {
            "x86_64" => Arch::X86_64,
            "aarch64" => Arch::Aarch64,
            other => bail!("packaging for {other} processors is not supported"),
        };
        Ok(Self { system, arch })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Format {
    Tarball,
    Deb,
    Rpm,
    Appimage,
    Flatpak,
    MacosPortable,
    Dmg,
    WindowsPortable,
    Nsis,
    Msi,
}

impl Format {
    pub fn system(self) -> System {
        match self {
            Self::Tarball | Self::Deb | Self::Rpm | Self::Appimage | Self::Flatpak => System::Linux,
            Self::MacosPortable | Self::Dmg => System::Macos,
            Self::WindowsPortable | Self::Nsis | Self::Msi => System::Windows,
        }
    }

    pub fn all_for(system: System) -> Vec<Self> {
        Self::value_variants()
            .iter()
            .copied()
            .filter(|format| format.system() == system)
            .collect()
    }

    fn ending(self) -> &'static str {
        match self {
            Self::Tarball => ".tar.gz",
            Self::Deb => ".deb",
            Self::Rpm => ".rpm",
            Self::Appimage => ".AppImage",
            Self::Flatpak => ".flatpak",
            Self::MacosPortable | Self::WindowsPortable => "-portable.zip",
            Self::Dmg => ".dmg",
            Self::Nsis => "-setup.exe",
            Self::Msi => "-setup.msi",
        }
    }

    pub fn file_name(self, version: &str, arch: Arch) -> String {
        format!(
            "api-kitten-v{version}-{}-{}{}",
            self.system().name(),
            arch.name(),
            self.ending()
        )
    }
}

#[cfg(test)]
#[path = "../tests/artifact.rs"]
mod tests;
