use std::ffi::OsString;
use std::path::PathBuf;

use directories::ProjectDirs;

use crate::StorageError;

pub const DATA_DIR_VARIABLE: &str = "API_KITTEN_DATA_DIR";

pub(crate) fn data_dir() -> Result<PathBuf, StorageError> {
    choose_data_dir(std::env::var_os(DATA_DIR_VARIABLE), system_data_dir())
}

fn choose_data_dir(requested: Option<OsString>, system: Option<PathBuf>) -> Result<PathBuf, StorageError> {
    requested
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or(system)
        .ok_or(StorageError::NoDataDirectory)
}

fn system_data_dir() -> Option<PathBuf> {
    ProjectDirs::from("", "", "API Kitten").map(|dirs| dirs.data_local_dir().to_path_buf())
}

#[cfg(test)]
#[path = "../tests/data_dir.rs"]
mod tests;
