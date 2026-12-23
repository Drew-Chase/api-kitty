use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use semver::Version;

const FLATPAK_MARK: &str = "/.flatpak-info";
const CARGO_MARK: &str = ".cargo-lock";
const UNINSTALLER: &str = "uninstall.exe";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Installation {
    Tarball(PathBuf),
    AppImage(PathBuf),
    Deb(PathBuf),
    Rpm(PathBuf),
    MacBundle(PathBuf),
    WindowsPortable(PathBuf),
    WindowsSetup(PathBuf),
    WindowsMsi(PathBuf),
    Unmanaged,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum System {
    Linux,
    Macos,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PackageOwner {
    Dpkg,
    Rpm,
}

#[derive(Debug)]
struct Surroundings {
    system: System,
    program: PathBuf,
    app_image: Option<PathBuf>,
    app_image_mount: Option<PathBuf>,
    is_flatpak: bool,
    owner: Option<PackageOwner>,
    program_files: Option<PathBuf>,
}

impl Installation {
    pub fn detect() -> Self {
        match Surroundings::here() {
            Some(surroundings) => surroundings.installation(),
            None => Self::Unmanaged,
        }
    }

    pub fn can_update(&self) -> bool {
        *self != Self::Unmanaged
    }

    pub fn asset_name(&self, version: &Version) -> Option<String> {
        let (system, ending) = match self {
            Self::Tarball(_) => ("linux", ".tar.gz"),
            Self::AppImage(_) => ("linux", ".AppImage"),
            Self::Deb(_) => ("linux", ".deb"),
            Self::Rpm(_) => ("linux", ".rpm"),
            Self::MacBundle(_) => ("macos", "-portable.zip"),
            Self::WindowsPortable(_) => ("windows", "-portable.zip"),
            Self::WindowsSetup(_) => ("windows", "-setup.exe"),
            Self::WindowsMsi(_) => ("windows", "-setup.msi"),
            Self::Unmanaged => return None,
        };
        Some(format!("api-kitten-v{version}-{system}-{}{ending}", env::consts::ARCH))
    }
}

impl Surroundings {
    fn here() -> Option<Self> {
        let system = match env::consts::OS {
            "linux" => System::Linux,
            "macos" => System::Macos,
            "windows" => System::Windows,
            _ => return None,
        };
        let program = env::current_exe().ok()?;
        let is_packaged = system == System::Linux && program.starts_with("/usr");
        Some(Self {
            owner: is_packaged.then(|| owner_of(&program)).flatten(),
            system,
            program,
            app_image: env::var_os("APPIMAGE").map(PathBuf::from),
            app_image_mount: env::var_os("APPDIR").map(PathBuf::from),
            is_flatpak: Path::new(FLATPAK_MARK).exists(),
            program_files: env::var_os("ProgramFiles").map(PathBuf::from),
        })
    }

    fn installation(self) -> Installation {
        let Some(folder) = self.program.parent().map(Path::to_owned) else {
            return Installation::Unmanaged;
        };
        if self.is_flatpak || folder.join(CARGO_MARK).exists() {
            return Installation::Unmanaged;
        }
        match self.system {
            System::Linux => self.on_linux(&folder),
            System::Macos => self.on_macos(),
            System::Windows => self.on_windows(&folder),
        }
    }

    fn on_linux(self, folder: &Path) -> Installation {
        if let (Some(image), Some(mount)) = (self.app_image, self.app_image_mount)
            && self.program.starts_with(mount)
        {
            return in_place(Installation::AppImage(image.clone()), image.parent());
        }
        match self.owner {
            Some(PackageOwner::Dpkg) => Installation::Deb(self.program),
            Some(PackageOwner::Rpm) => Installation::Rpm(self.program),
            None if self.program.starts_with("/usr") => Installation::Unmanaged,
            None => in_place(Installation::Tarball(self.program), Some(folder)),
        }
    }

    fn on_macos(self) -> Installation {
        let is_bundle = |path: &&Path| path.extension().is_some_and(|extension| extension == "app");
        match self.program.ancestors().find(is_bundle) {
            Some(bundle) => in_place(Installation::MacBundle(bundle.to_owned()), bundle.parent()),
            None => Installation::Unmanaged,
        }
    }

    fn on_windows(self, folder: &Path) -> Installation {
        if folder.join(UNINSTALLER).exists() {
            return Installation::WindowsSetup(self.program);
        }
        if self.program_files.is_some_and(|files| self.program.starts_with(files)) {
            return Installation::WindowsMsi(self.program);
        }
        in_place(Installation::WindowsPortable(self.program), Some(folder))
    }
}

fn in_place(installation: Installation, folder: Option<&Path>) -> Installation {
    let is_writable = folder.is_some_and(|folder| tempfile::tempfile_in(folder).is_ok());
    if is_writable {
        installation
    } else {
        Installation::Unmanaged
    }
}

fn owner_of(program: &Path) -> Option<PackageOwner> {
    let owns = |command: &str, option: &str| {
        let mut asking = Command::new(command);
        asking.arg(option).arg(program);
        asking.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        asking.status().is_ok_and(|status| status.success())
    };
    if owns("dpkg-query", "--search") {
        Some(PackageOwner::Dpkg)
    } else if owns("rpm", "-qf") {
        Some(PackageOwner::Rpm)
    } else {
        None
    }
}

#[cfg(test)]
#[path = "../tests/installation.rs"]
mod tests;
