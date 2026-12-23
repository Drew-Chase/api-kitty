use std::path::Path;

use self_update::Error;
use self_update::backends::github::{Update, UpdateBuilder};

use super::download::{CHECKSUMS, DOWNLOAD_TIMEOUT, LARGEST_DOWNLOAD, share};
use crate::{Installation, Release, ReleaseSource, UpdateError};

const PROGRAM: &str = "api-kitten";
const BUNDLE: &str = "API Kitten.app";

pub fn program(
    source: &ReleaseSource,
    release: &Release,
    asset: &str,
    program: &Path,
    installation: &Installation,
    on_progress: impl Fn(f32) + Send + Sync + 'static,
) -> Result<(), UpdateError> {
    let mut update = configure(source, release, asset, on_progress);
    update.bin_install_path(program).verify_binary(make_runnable);
    if !matches!(installation, Installation::AppImage(_)) {
        let extension = std::env::consts::EXE_SUFFIX;
        update.bin_path_in_archive(format!("{PROGRAM}-v{}/{PROGRAM}{extension}", release.version));
    }
    run(&update)
}

pub fn bundle(
    source: &ReleaseSource,
    release: &Release,
    asset: &str,
    bundle: &Path,
    on_progress: impl Fn(f32) + Send + Sync + 'static,
) -> Result<(), UpdateError> {
    let mut update = configure(source, release, asset, on_progress);
    update.bundle_path_in_archive(BUNDLE).bundle_install_path(bundle);
    run(&update)
}

fn configure(
    source: &ReleaseSource,
    release: &Release,
    asset: &str,
    on_progress: impl Fn(f32) + Send + Sync + 'static,
) -> UpdateBuilder {
    let asset = asset.to_owned();
    let mut update = Update::configure();
    update
        .repo_owner(&source.owner)
        .repo_name(&source.repository)
        .api_base_url(&source.api)
        .bin_name(PROGRAM)
        .current_version("0.0.0")
        .release_tag(format!("v{}", release.version))
        .asset_matcher(move |assets| assets.iter().find(|found| found.name() == asset).cloned())
        .checksum_from_asset(CHECKSUMS)
        .timeout(DOWNLOAD_TIMEOUT)
        .max_download_size(LARGEST_DOWNLOAD)
        .progress_callback(move |done, total| on_progress(share(done, total)))
        .unattended();
    update
}

fn run(update: &UpdateBuilder) -> Result<(), UpdateError> {
    let update = update.build().map_err(UpdateError::Replace)?;
    update.update().map(|_| ()).map_err(|error| match error {
        Error::ChecksumMismatch { .. } => UpdateError::Damaged,
        Error::ChecksumSourceInvalid { .. } => UpdateError::NoChecksum,
        Error::Transport(_) | Error::HttpStatus { .. } => UpdateError::Download(error),
        error => UpdateError::Replace(error),
    })
}

#[cfg(unix)]
fn make_runnable(program: &Path) -> self_update::errors::Result<()> {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt;

    Ok(set_permissions(program, Permissions::from_mode(0o755))?)
}

#[cfg(not(unix))]
fn make_runnable(_: &Path) -> self_update::errors::Result<()> {
    Ok(())
}
