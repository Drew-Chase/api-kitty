use std::io;
use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("no home folder was found for app data; set API_KITTEN_DATA_DIR to a writable folder")]
    NoDataDirectory,
    #[error("could not access {path}: {source}; check the folder's permissions and free space")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("could not encode data for {path}: {source}; paths must be valid Unicode")]
    Encode {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("the system keychain failed: {0}; unlock it and try again")]
    Keychain(String),
}

impl StorageError {
    pub(crate) fn io(path: impl Into<PathBuf>) -> impl FnOnce(io::Error) -> Self {
        let path = path.into();
        |source| Self::Io { path, source }
    }
}
