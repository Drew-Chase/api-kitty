use std::ffi::OsString;
use std::path::PathBuf;

pub const USAGE: &str = "\
Usage: api-kitten [SPEC]

  SPEC           An OpenAPI 3 file to open, YAML or JSON
  -V, --version  Print the version
  -h, --help     Print this help";

#[derive(Debug, PartialEq, Eq)]
pub enum Launch {
    ShowVersion,
    ShowUsage,
    Open(Option<PathBuf>),
    Refuse(String),
}

impl Launch {
    pub fn from_arguments(arguments: impl Iterator<Item = OsString>) -> Self {
        let mut spec = None;
        let mut only_paths = false;
        for argument in arguments {
            match argument.to_str() {
                Some("--") if !only_paths => only_paths = true,
                Some("--version" | "-V") if !only_paths => return Self::ShowVersion,
                Some("--help" | "-h") if !only_paths => return Self::ShowUsage,
                Some(option) if !only_paths && option.starts_with('-') => {
                    return Self::Refuse(format!("Unknown option {option}."));
                }
                _ if spec.is_some() => return Self::Refuse("Only one spec can be opened at a time.".to_owned()),
                _ => spec = Some(PathBuf::from(argument)),
            }
        }
        Self::Open(spec)
    }
}

#[cfg(test)]
#[path = "../tests/launch.rs"]
mod tests;
