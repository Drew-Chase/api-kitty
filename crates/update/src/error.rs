use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("GitHub did not send the list of releases. Check your connection and try again.")]
    List(#[source] self_update::errors::Error),
    #[error("This release has no download for your computer. Get it from the release page.")]
    NoDownload,
    #[error("The download did not finish. Check your connection and try again.")]
    Download(#[source] self_update::errors::Error),
    #[error("The download is damaged, so it was not installed. Try again.")]
    Damaged,
    #[error("The release has no checksum for this download, so it was not installed.")]
    NoChecksum,
    #[error("The update could not be installed: {0}")]
    Replace(#[source] self_update::errors::Error),
    #[error("The update needs an administrator's permission to install.")]
    NotAllowed,
    #[error("{program} could not install the update.")]
    Installer { program: &'static str },
    #[error("This copy can't update itself. Get the new version from the release page.")]
    Unmanaged,
    #[error("Could not write the update to {path}: {source}")]
    Write { path: PathBuf, source: std::io::Error },
    #[error("Could not start {program}: {source}")]
    Start { program: String, source: std::io::Error },
}
